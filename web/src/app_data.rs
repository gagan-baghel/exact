//! Publication-time app sources (LLP 1177.023 §5.4 and §6).
use crate::{diagnostic, lowering, plan::Plan, provenance};
use exact_data_seam::{DataError, DataSource};
use exact_diag::Diagnostic;
use exact_plan::bytecode::instructions;
use exact_plan::{
    asm::Asm, builder::PlanBuilder, DerivesId, Opcode, Operand, TypeKind, TypesId, Value,
};
use std::path::Path;

#[path = "app_data_esm.rs"]
pub(crate) mod esm;
#[path = "app_data_rust.rs"]
mod rust;
#[path = "app_data_rust_plan.rs"]
pub(crate) mod rust_plan;
#[path = "app_data_snapshot.rs"]
pub mod rust_snapshot;
pub use rust_plan::{Entry as RustBakeEntry, Refusal as RustBakeRefusal};
#[path = "app_data_types.rs"]
pub(crate) mod types;

pub(crate) const MODULE: &str = "app.ts";
pub(crate) const WASM_DIGEST: &str = "app_data_wasm_sha256";

pub(crate) enum Input {
    TypeScript(esm::Inputs, esm::AppModule),
    Owned(esm::AppModule),
    Wasm(String),
}
const MODULE_BYTES: u64 = 1024;
const ARGUMENT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone)]
struct Count {
    name: String,
    unit: u16,
    #[cfg(test)]
    work: tests::Work,
}

impl Count {
    // Match the entire module before interpreting its one operation. No name
    // outside the function's two local bindings is available to its body.
    fn read(name: &str, bytes: &[u8]) -> Option<Self> {
        let prefix = format!(
            "export function {name}(text: string): number {{\n  let total = 0;\n  for (let index = 0; index < text.length; index++) {{\n    if (text.charCodeAt(index) === "
        );
        let literal = std::str::from_utf8(bytes)
            .ok()?
            .trim()
            .strip_prefix(&prefix)?
            .strip_suffix(") total++;\n  }\n  return total;\n}")?;
        let unit = literal
            .parse::<u16>()
            .ok()
            .filter(|unit| unit.to_string() == literal)?;
        Some(Self {
            name: name.into(),
            unit,
            #[cfg(test)]
            work: Default::default(),
        })
    }

    fn run(&self, text: &str) -> usize {
        text.encode_utf16()
            .filter(|unit| {
                #[cfg(test)]
                self.work.visit();
                *unit == self.unit
            })
            .count()
    }
}

impl DataSource for Count {
    fn query(&mut self, source: &str, args: &[Value]) -> Result<Value, DataError> {
        if source != self.name {
            return Err(DataError::UnknownSource(source.into()));
        }
        let text = match args {
            [arg] => arg.as_str().filter(|text| text.len() <= ARGUMENT_BYTES),
            _ => None,
        }
        .ok_or_else(|| DataError::BadArguments("Expected one string of at most 16 MiB".into()))?;
        #[cfg(test)]
        self.observe_query(text);
        Ok(Value::Number(self.run(text) as f64))
    }
}

pub(crate) fn specialize(
    compiled: &mut exact_plan::Plan,
    map: &contract::SourceMap,
    app: &Path,
    manifest: &serde_json::Value,
    test_hooks: bool,
    resolve: &mut crate::ResolveInput,
    private: Option<&mut esm::PrivateMaps>,
) -> Result<Option<Input>, Box<Diagnostic>> {
    let names = source_names(compiled);
    let Some(name) = names.first().map(String::as_str) else {
        return Ok(None);
    };
    if let Some(package) = manifest["rust"]["module"]["package"].as_str() {
        let (plan, digest) = rust::specialize(compiled, map, app, name, package)?;
        *compiled = plan;
        return Ok(Some(Input::Wasm(digest)));
    }
    let entry = compiled
        .resources
        .iter()
        .find(|row| compiled.str(row.source) == name);
    let at = entry.map_or(name, |row| compiled.str(row.name));
    let diagnostic = |message: &str, fix: &str| {
        let message = entry.map_or_else(
            || message.into(),
            |row| crate::list_maximum::without_carrier(compiled, row.ty, at, message),
        );
        let mut d = diagnostic::refusal(
            diagnostic::STATIC,
            format!("App source {name} {message}"),
            fix,
        );
        d.range = provenance::declared(map, at, app).ok().flatten();
        Box::new(d)
    };
    let ineligible = |reason: &str| {
        diagnostic(
            &format!("cannot be specialised: {reason}"),
            "Use a declared source or export a pure named function from app.ts",
        )
    };
    let carrier = |reason: &str| {
        diagnostic(
            &format!("needs a carrier: {reason}"),
            "Give this source fixed publication arguments without refresh or use a declared source",
        )
    };
    if crate::modules::app_sources(manifest) {
        if !resolve(&app.join("modules/web/index.mjs"))
            .is_ok_and(|p| p.starts_with(app) && p.is_file())
        {
            if app.join("modules/web").exists() {
                return Err(diagnostic(
                    "needs modules/web/index.mjs because modules/web takes precedence over app.ts",
                    "Export implementation() from modules/web/index.mjs with all source methods and file handlers, or move them to named exports in app.ts and move modules/web outside the app",
                ));
            }
            if !app.join(MODULE).is_file() {
                return Err(diagnostic(
                    "needs modules/web/index.mjs or app.ts",
                    "Export the source from app.ts or provide implementation() in modules/web/index.mjs",
                ));
            }
        }
        esm::admit_resources(compiled, &names).map_err(|reason| carrier(&reason))?;
        return Ok(Some(Input::Owned(esm::AppModule::owned(names))));
    }
    let path = resolve(&app.join(MODULE))
        .map_err(|_| carrier("no specialisable app.ts for this resource"))?;
    if !path.starts_with(app) || !path.is_file() {
        return Err(ineligible("app.ts must be a file inside the app directory"));
    }
    let bytes = esm::read_module(&path, MODULE).map_err(|reason| ineligible(&reason))?;
    // A runner can replace even a call whose arguments are fixed at publication.
    let try_count_bake = !test_hooks
        && names.len() == 1
        && compiled.mutations.is_empty()
        && bytes.len() as u64 <= MODULE_BYTES;
    if try_count_bake {
        if let Some(mut data) = Count::read(name, &bytes) {
            let plan = Plan::new(compiled);
            let own = |row: &exact_plan::ResourcesRow| plan.str(row.source) == name;
            if plan.resources.is_empty() || !plan.resources.iter().all(own) {
                return Err(carrier("this slice needs only the app source's resources"));
            }
            let mut literals = Vec::with_capacity(plan.resources.len());
            for row in &plan.resources {
                if !fixed_lifetime(row) {
                    return Err(carrier(
                        "the call has a resource lifetime beyond a fixed first answer",
                    ));
                }
                if plan.type_(row.ty).kind != TypeKind::Number {
                    return Err(ineligible("the resource must answer a number"));
                }
                let Some(id) = row.args.iter().next().filter(|_| row.args.len == 1) else {
                    return Err(ineligible("the export takes one string"));
                };
                let arg = lowering::lower(&plan, plan.arg(id).expr);
                match arg.map(|body| body.value) {
                    Ok(lowering::Expr::Text(text)) if text.len() <= ARGUMENT_BYTES => {
                        literals.push(Value::str(&text));
                    }
                    Ok(lowering::Expr::Text(_)) => {
                        return Err(ineligible("the argument exceeds 16 MiB"));
                    }
                    _ => return Err(carrier("arguments can vary at run time")),
                }
            }
            let reads = resource_steps(compiled).map_err(|reason| ineligible(&reason))?;
            if reads.iter().any(|step| step.op == Opcode::Refresh) {
                return Err(carrier("the call can refresh at run time"));
            }
            let selected = vec![true; compiled.resources.len()];
            let baked = seed_literals(compiled.clone(), &mut data, literals)
                .map_err(|error| ineligible(&format!("bake failed ({error})")))?;
            *compiled = fold(baked, &reads, &selected).map_err(|reason| ineligible(&reason))?;
            return Ok(Some(Input::TypeScript(
                esm::Inputs::from([(MODULE.into(), bytes)]),
                esm::AppModule::default(),
            )));
        }
    }
    esm::admit_resources(compiled, &names).map_err(|reason| carrier(&reason))?;
    let (inputs, module) = esm::prepare(app, &path, bytes, &names, compiled, resolve, private)
        .map_err(|reason| ineligible(&reason))?;
    Ok(Some(Input::TypeScript(inputs, module)))
}
/// Check the first frame over its keyed answers, then finish folding in the same builder.
fn seed_literals(
    plan: exact_plan::Plan,
    data: &mut Count,
    literals: Vec<Value>,
) -> Result<PlanBuilder, String> {
    let name = data.name.clone();
    let mut builder = PlanBuilder::from_plan(plan);
    for (index, literal) in literals.into_iter().enumerate() {
        let args = [literal];
        let value = data
            .query(&name, &args)
            .map_err(|error| error.to_string())?;
        let id = exact_plan::ResourcesId(index as u32);
        builder.set_resource_initial(id, &value);
        builder.set_resource_initial_args(id, &args);
    }
    contract::bake(builder.plan().clone(), ()).map_err(|error| error.to_string())?;
    Ok(builder)
}

pub(crate) fn source_names(plan: &exact_plan::Plan) -> Vec<String> {
    plan.sources
        .iter()
        .map(|s| plan.str(s.name))
        .filter(|name| app_source(plan, name))
        .map(str::to_owned)
        .collect()
}

fn app_source(plan: &exact_plan::Plan, name: &str) -> bool {
    !exact_plan::host_owned_source(name)
        && plan.fetch_named(name).is_none()
        && plan.module_named(name).is_none()
}

/// These fields describe the publication. An update sequence or staging
/// state still needs an installed delivery host.
pub(crate) fn delivery(
    compiled: &mut exact_plan::Plan,
    manifest: &contract::Manifest,
    production: bool,
) -> Result<(), Box<Diagnostic>> {
    use exact_plan_analysis::delivery::{Delivery, SOURCE};
    if !compiled
        .resources
        .iter()
        .any(|r| compiled.str(r.source) == SOURCE)
    {
        return Ok(());
    }
    let metadata = Delivery {
        version: manifest.version().unwrap_or("1.0.0").into(),
        build_number: manifest.build_number("web").unwrap_or("1").into(),
        production,
        ..Default::default()
    };
    let mut selected = vec![false; compiled.resources.len()];
    let mut builder = PlanBuilder::from_plan(compiled.clone());
    for (index, row) in compiled.resources.iter().enumerate() {
        if compiled.str(row.source) != SOURCE || !fixed_lifetime(row) || !row.args.is_empty() {
            continue;
        }
        let fields = compiled
            .type_(row.ty)
            .fields
            .iter()
            .map(|field| {
                let name = compiled.str(compiled.field(field).name);
                match name {
                    "version" | "buildNumber" | "production" => metadata.field(name),
                    _ => None,
                }
            })
            .collect::<Option<Vec<_>>>();
        let Some(fields) = fields else { continue };
        let value = Value::record(fields);
        if value.conforms(compiled, row.ty) {
            let id = exact_plan::ResourcesId(index as u32);
            builder.set_resource_initial(id, &value);
            builder.set_resource_initial_args(id, &[]);
            selected[index] = true;
        }
    }
    if selected.contains(&true) {
        *compiled = resource_steps(compiled)
            .and_then(|reads| fold(builder, &reads, &selected))
            .map_err(|reason| {
                diagnostic::refusal(
                    diagnostic::STATIC,
                    format!("Cannot publish exactDelivery(): {reason}"),
                    "Read version, buildNumber or production without refreshing the resource",
                )
            })?;
    }
    Ok(())
}

fn fixed_lifetime(row: &exact_plan::ResourcesRow) -> bool {
    !row.reader
        && !row.keep
        && !row.transient
        && row.placeholder.is_none()
        && row.each.is_empty()
        && row.gate.is_empty()
}

fn reads_page(plan: &Plan, step: &exact_plan::bytecode::Instruction) -> bool {
    step.op.operands() == [Operand::Idx("resources")]
        && plan
            .pagination(exact_plan::ResourcesId(step.args[0] as u32))
            .is_some()
}

fn resource_steps(
    plan: &exact_plan::Plan,
) -> Result<Vec<exact_plan::bytecode::Instruction>, String> {
    let mut reads = Vec::new();
    for step in instructions(&plan.code_bytes()) {
        let step = step.map_err(|error| format!("cannot read plan code ({error:?})"))?;
        if step.op.operands() != [Operand::Idx("resources")] {
            continue;
        }
        reads.push(step);
    }
    Ok(reads)
}

fn fold(
    mut b: PlanBuilder,
    reads: &[exact_plan::bytecode::Instruction],
    selected: &[bool],
) -> Result<exact_plan::Plan, String> {
    let guards = crate::baked_arms::mark(&mut b, selected);
    let mut answers = Vec::new();
    let mut positions = Vec::new();
    let mut retained = 0;
    for (index, &selected) in selected.iter().enumerate() {
        let plan = b.plan();
        let row = &plan.resources[index];
        if selected {
            let name = plan.str(row.name).to_owned();
            let ty = row.ty;
            let value = Value::from_bytes(plan.bytes(row.initial))
                .map_err(|_| format!("{name} has no baked answer"))?;
            if !value.conforms(plan, ty) {
                return Err(format!(
                    "{name} has a baked answer outside its declared shape"
                ));
            }
            if row.initial_args.len == 0 {
                return Err(format!("{name} has no baked argument identity"));
            }
            let mut asm = Asm::new();
            push_answer(&mut b, &mut asm, ty, &value);
            let body = b.code(asm);
            answers.push(Some(b.derive(&name, ty, body)));
            positions.push(None);
        } else {
            answers.push(None);
            positions.push(Some(exact_plan::ResourcesId(retained)));
            retained += 1;
        }
    }
    let bool_ty = b.primitive(TypeKind::Bool);
    let settled = constant(&mut b, "#app-data-current", bool_ty, &Value::Bool(true));
    let idle = constant(&mut b, "#app-data-idle", bool_ty, &Value::Bool(false));
    let failure_ty = b
        .plan()
        .types
        .iter()
        .position(|ty| b.plan().str(ty.name) == "Failure");
    let failure = failure_ty.map(|id| {
        let ty = b.option(TypesId(id as u32));
        constant(&mut b, "#app-data-failure", ty, &Value::Option(None))
    });
    let mut folded = b.finish().map_err(|error| error.to_string())?;
    for (region, subject) in guards {
        folded.regions[region].subject = subject;
    }
    for step in reads {
        let index = step.args[0] as usize;
        let code = folded.code_mut();
        let id = if let Some(position) = positions[index] {
            position.0
        } else {
            code[step.pc] = Opcode::LoadDerive as u8;
            match step.op {
                Opcode::LoadResource => answers[index].expect("the answer was selected"),
                Opcode::CurrentResource => settled,
                Opcode::FailureResource => failure.ok_or("the plan has no Failure shape")?,
                Opcode::PendingResource | Opcode::FailedResource => idle,
                _ => return Err("the call can refresh at run time".into()),
            }
            .0
        };
        code[step.pc + 1..step.pc + 5].copy_from_slice(&id.to_le_bytes());
    }
    let position = |id: exact_plan::ResourcesId| {
        positions[id.0 as usize].ok_or("a retained call depends on the lifetime of a baked call")
    };
    let mut index = 0;
    folded.resources.retain(|_| {
        let keep = positions[index].is_some();
        index += 1;
        keep
    });
    for row in &mut folded.resources {
        row.placeholder = row.placeholder.map(position).transpose()?;
    }
    for row in &mut folded.mutation_refreshes {
        row.resource = position(row.resource)?;
    }
    for i in 0..folded.resource_pages.len() {
        let page = &folded.resource_pages[i];
        let resource = position(page.resource)?;
        // Distinct status reads can become one derive when their answers are fixed.
        let key = exact_plan::bytecode::page_query_key(&folded, resource, page.next_expr)?.finish();
        if folded.code(page.query_key_expr) != key {
            folded.resource_pages[i].query_key_expr = exact_plan::Code {
                offset: folded.code_len() as u32,
                len: key.len() as u32,
            };
            folded.code_mut().extend(key);
        }
        folded.resource_pages[i].resource = resource;
    }
    folded.validate().map_err(|error| error.to_string())?;
    Ok(folded)
}

fn constant(b: &mut PlanBuilder, name: &str, ty: TypesId, value: &Value) -> DerivesId {
    let body = b.constant(value);
    b.derive(name, ty, body)
}

fn push_answer(b: &mut PlanBuilder, asm: &mut Asm, ty: TypesId, value: &Value) {
    match value {
        Value::Number(n) => {
            asm.number(*n);
        }
        Value::Bool(flag) => {
            asm.bool(*flag);
        }
        text @ exact_plan::str_value!() => {
            asm.str(b.str(text.as_str().unwrap()));
        }
        Value::Unit => {
            asm.simple(Opcode::Unit);
        }
        Value::Option(None) => {
            asm.simple(Opcode::None);
        }
        Value::Option(Some(value)) => {
            push_answer(b, asm, b.plan().type_(ty).elem.unwrap(), value);
            asm.simple(Opcode::Some);
        }
        Value::List(items) => {
            let elem = b.plan().type_(ty).elem.unwrap();
            for item in items.iter() {
                push_answer(b, asm, elem, item);
            }
            asm.list(items.len() as u32);
        }
        Value::Record(items) => {
            for (field, item) in b.plan().type_(ty).fields.iter().zip(items.iter()) {
                push_answer(b, asm, b.plan().field(field).ty, item);
            }
            asm.record(ty);
        }
    }
}

#[cfg(test)]
#[path = "app_data_tests.rs"]
mod tests;
