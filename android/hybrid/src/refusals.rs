use crate::ActiveEngine;
use exact_engine_api::{Engine, Verdict};

#[derive(Default)]
pub(super) struct Refusals {
    next: u64,
    #[cfg(test)]
    lines: Vec<String>,
}

impl Refusals {
    pub(super) fn report(&mut self, engine: &ActiveEngine) {
        // A drain may run several turns. The engine retains its last turn even after forget_turns.
        for turn in engine.call_turns(self.next) {
            let verdict = turn.verdict;
            if !matches!(
                verdict,
                Verdict::CommitRefused | Verdict::AppRefused | Verdict::ReplyRefused
            ) {
                continue;
            }
            let index = turn.index;
            let reason = match engine.action_refusal(index) {
                Some(action) => action.message(engine.plan()),
                None => engine
                    .refusal(index)
                    .unwrap_or_else(|| verdict.fix())
                    .into(),
            };
            let line = format!("Turn {index} {verdict:?}. {reason}");
            #[cfg(test)]
            self.lines.push(line);
            #[cfg(not(test))]
            warn(&line);
        }
        self.next = engine.next_turn_index();
    }
}

#[cfg(not(test))]
fn warn(line: &str) {
    use std::ffi::{c_char, c_int, CString};

    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }
    const ANDROID_LOG_WARN: c_int = 5;
    let text = CString::new(line.replace(['\0', '\r', '\n'], " ")).unwrap();
    // Both strings stay live for the synchronous liblog call.
    unsafe { __android_log_write(ANDROID_LOG_WARN, c"Exact".as_ptr(), text.as_ptr()) };
}

#[test]
fn a_later_press_cannot_hide_or_repeat_a_refusal() {
    use crate::{FixedMeasure, Session};
    use exact_engine_api::{Event, Viewport};

    let plan = contract::compile(
        r#"component App:
  state taps = 0
  action fail:
    taps = taps / 0
  action add:
    taps = taps + 1
  view:
    main:
      button "Refuse" press=fail
      button "Add" press=add
      text `Taps ${taps}`
"#,
    )
    .unwrap();
    let viewport = Viewport {
        width: 390.,
        height: 844.,
        font: 16.,
    };
    let mut host = Session::boot(
        &plan.encode(),
        1,
        viewport,
        Default::default(),
        FixedMeasure,
    )
    .unwrap();
    host.take_and_acknowledge_delta().unwrap();
    let children = &host.snapshot().item(host.roots()[0]).unwrap().children;
    let (fail, add) = (children[0], children[1]);
    for node in [fail, add] {
        assert_eq!(host.engine.post(Event::Press { node }), Verdict::Queued);
    }
    assert_eq!(host.drain_engine(), Verdict::Accepted);
    host.pump_loader(1);
    assert_eq!(
        host.engine.post(Event::Press { node: fail }),
        Verdict::Queued
    );
    assert_eq!(host.drain_engine(), Verdict::CommitRefused);
    host.pump_loader(2);
    host.pump_loader(3);
    let lines = &host.refusals.lines;
    assert_eq!(lines.len(), 2);
    assert_ne!(lines[0], lines[1]);
    for line in lines {
        assert!(
            line.contains("CommitRefused") && line.contains("NonFiniteValue"),
            "{line}"
        );
    }
}
