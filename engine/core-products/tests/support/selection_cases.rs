use exact_plan::Plan;
use std::{fs, path::Path};

// Each pair differs in the one capability its added binding or declaration needs.
// The first source includes the fragment, the second omits or replaces it.
pub const UIKIT: &[(&str, &str, &str, &str)] = &[
    (
        "selection-group",
        r#"component App:
  state active = true
  action toggle:
    active = !active
  view:
    column:
      button "Toggle" press=toggle user-select="none" testId="apply"
      column user-select="text" testId="owner":
        text "Body"
        for name in ["Caption", "Credit"] key=name:
          column disabled=active inert=active:
            row user-select="none":
              text name
"#,
        r#" user-select="text""#,
        "",
    ),
    (
        "blur-query",
        r#"component App:
  state query = " "
  state shown = true
  derive effect = query.trim().isEmpty() ? "blur(4px)" : "none"
  action change:
    query = query == " " ? "Lake" : " "
  action toggle:
    shown = !shown
  view:
    column:
      button "Change" press=change testId="change"
      button "Toggle" press=toggle testId="toggle"
      if shown:
        for name in ["Lake", "Peak"] key=name:
          text name testId=name filter=(name == "Lake" ? effect : "none")
        Panel(label="Fixed", query=" ")
        Panel(label="Live", query=query)
component Panel(label: string, query: string):
  derive effect = query.trim().isEmpty() ? "none" : "blur(3px)"
  view:
    text label testId=label filter=effect
"#,
        "query.trim().isEmpty()",
        r#"query == " ""#,
    ),
    (
        "selection-transition",
        r#"component App:
  view:
    column user-select="none" transition="opacity 120ms linear":
      text "Body"
"#,
        r#"user-select="none""#,
        r#"user-select="text""#,
    ),
    (
        "selection-paragraph",
        r#"component App:
  view:
    text "Body" user-select="none"
"#,
        r#"user-select="none""#,
        r#"user-select="text""#,
    ),
    (
        "rotation-query",
        r#"component App:
  state query = " "
  derive blank = query.trim().isEmpty()
  action toggle:
    query = query.trim().isEmpty() ? "South" : " "
  view:
    column:
      button "Toggle" press=toggle testId="toggle"
      for name in ["North", "South"] key=name:
        text name testId=name rotate=(blank == (name == "North") ? "90deg" : "none")
"#,
        "derive blank = query.trim().isEmpty()",
        r#"derive blank = query == " ""#,
    ),
];

pub const CASES: &[(&str, &str, &str, &str)] = &[
    (
        "outline",
        r#"component App:
  state shown = true
  action toggle:
    shown = !shown
  view:
    column:
      button "Toggle" press=toggle testId="apply"
      if shown:
        for i in range(2) key=i:
          row outline="none":
            text "Caption"
"#,
        r#" outline="none""#,
        "",
    ),
    (
        "row-length",
        r#"component App:
  state amount = 100
  action change:
    amount = amount + 1
  view:
    column:
      button "Go" press=change
      for i in range(4) key=i:
        view width=`${amount}px` height=6
"#,
        "`${amount}px`",
        "amount",
    ),
    (
        "card-width",
        r#"component App:
  state shown = false
  state cards = [1, 2]
  action show:
    shown = true
  action shrink:
    cards = [1]
  view:
    column:
      button "Show" press=show testId="show"
      button "Keep one" press=shrink testId="shrink"
      column testId="cards":
        if shown:
          for n in cards key=n:
            row width=(cards.length > 1 ? "calc(100vw - 96px)" : "calc(100vw - 48px)") height=32
"#,
        "cards.length > 1",
        "n > 0",
    ),
    (
        "fractional-percent",
        r#"component App:
  state amount = 100
  state count = 0
  action change:
    amount = 73.4 / 74.1 * 100
    count = 4
  view:
    column width=300:
      view width=`${amount}%` height=6 testId="bar"
      button "Go" press=change testId="go"
      for i in range(count) key=i:
        view width=`${amount}%` height=6 testId=`row-${i}`
"#,
        "width=`${amount}%` height=6 testId=`row-",
        "width=\"100%\" height=6 testId=`row-",
    ),
    (
        "fractional-percent-conditional",
        r##"component App:
  state done = 0
  action setDone(n: number):
    done = n
  view:
    column width=300 padding=48 gap=12:
      button "Half" press=setDone(3) testId="half"
      button "Two thirds" press=setDone(4) testId="thirds"
      button "Five sixths" press=setDone(5) testId="five"
      text `Done: ${done} of 6` testId="status"
      for k in [1, 2] key=k:
        row width=(k == 1 ? 2 : 1) height=4
      for id in [1] key=id:
        Meter(done=done)
component Meter:
  props:
    done: number
  view:
    row width=300 background-color="#CCCCCC":
      row width=`${done / 6 * 100}%` height=12 background-color="#0000FF" testId="bar"
"##,
        "width=`${done / 6 * 100}%`",
        "width=\"100%\"",
    ),
    (
        "notice-inset",
        r#"fn phone(gap: number) -> string = `calc(env(safe-area-inset-top) + ${gap}px)`
fn tablet(gap: number) -> string = `max(${gap}px, env(safe-area-inset-top))`
component App:
  state seen = false
  state pane = false
  state gap = 16
  action show:
    seen = true
  action switchPane:
    pane = !pane
  action shift:
    gap = -7.375
  view:
    main viewport-fit="cover" position="relative" width="100%" height="100%":
      button "Show" testId="show" press=show
      button "Switch" testId="switch" press=switchPane
      button "Shift" testId="shift" press=shift
      if seen:
        view testId="notice" position="absolute" top=(pane ? tablet(gap) : phone(gap)) left=`calc(env(safe-area-inset-left) - ${gap}px)` width=48 height=44
"#,
        "${gap}",
        "10",
    ),
    (
        "route-colour",
        r#"routes nav:
  tab home "/"
  tab cart "/cart"
  notfound

component App:
  action cart:
    nav = select(nav, "cart")
  action home:
    nav = select(nav, "home")
  view:
    column:
      text (top(nav).name) color=(top(nav).name == "home" ? "light-dark(#111, #eee)" : "light-dark(#222, #ddd)") testId="name"
      button "Cart" press=cart testId="cart"
      button "Home" press=home testId="home"
"#,
        r#"top(nav).name == "home""#,
        "true",
    ),
    (
        "photo-pull",
        r#"component App
  state pull = 0
  state visible = false
  action reveal
    visible = true
  action stretch
    pull = 17.375
  action extend
    pull = 190
  view
    column width=320
      button testId="show" press=reveal "Show"
      button testId="pull" press=stretch "Stretch"
      button testId="extend" press=extend "Extend"
      if visible
        column testId="photo" height=`calc(50cqh - env(safe-area-inset-top) / 2 + ${pull}px)` width=`calc(25% + 25cqw - env(safe-area-inset-left) - ${pull}px)`
"#,
        "${pull}",
        "0",
    ),
    (
        "mounted-leading",
        r#"component App:
  state diameter = 0
  action change:
    diameter = diameter == 0 ? 30.0192 : (diameter < 40 ? 40 : diameter + 0.5)
  view:
    column:
      button "Go" press=change testId="go"
      if diameter > 0:
        text "A" testId="letter" font-size=(diameter * 0.5) line-height=`${diameter}px`
"#,
        " line-height=`${diameter}px`",
        " width=`${diameter}px`",
    ),
    (
        "factor-leading",
        r#"component App:
  state diameter = 36
  action change:
    diameter = diameter + 4
  view:
    column line-height=1:
      button "Go" press=change testId="go"
      if diameter > 36:
        text "A" testId="letter" font-size=20 line-height=`${diameter}px`
"#,
        "line-height=`${diameter}px`",
        "width=`${diameter}px`",
    ),
    (
        "literal-leading",
        r#"component App:
  view:
    column font-size=20:
      text "A" testId="letter" line-height="1.5rem"
"#,
        "1.5rem",
        "40px",
    ),
    (
        "unit-leading",
        r#"component App:
  state size = 1.5
  action change:
    size = size + 0.5
  view:
    column font-size=20:
      button "Go" press=change testId="go"
      text "A" testId="direct" line-height=`${size}rem`
      if size > 0:
        text "B" testId="mounted" line-height=`${size}rem`
"#,
        "`${size}rem`",
        "`${size}px`",
    ),
    (
        "template-leading",
        r#"fn leading(n: number) -> string = `calc(2rem + ${n}px)`
component App:
  state visible = false
  action show:
    visible = true
  view:
    column:
      button "Go" press=show testId="go"
      if visible:
        text "A" testId="letter" font-size=20 line-height=leading(4)
"#,
        "calc(2rem",
        "calc(3rem",
    ),
    (
        "mixed-leading",
        r#"fn leading(n: number) -> string = `calc(2rem + ${n}px)`
component App:
  state size = 40
  action change:
    size = size + 0.5
  view:
    column font-size=20:
      button "Go" press=change testId="go"
      if size > 0:
        text "A" testId="fixed" line-height=leading(4)
        text "B" testId="live" line-height=`${size}px`
      text "C" testId="choice" line-height=(size == 40 ? "1.5rem" : "2rem")
"#,
        "line-height=`${size}px`",
        "width=`${size}px`",
    ),
    (
        "metric-leading",
        r#"component App:
  state h = "26px"
  action change:
    h = h == "26px" ? " calc(sample.live + space.md) " : h == " calc(sample.live + space.md) " ? "space.md" : "26px"
  view:
    column font-size=20:
      button "Go" testId="go" press=change
      text "Static" testId="fixed" line-height="calc(sample.live + space.md)"
      text "Spaced" testId="spaced" line-height=" space.md "
      text "Direct" testId="direct" line-height=h
      if h != "hidden":
        text "Mounted" testId="mounted" line-height=h
"#,
        "line-height=h",
        "line-height=h",
    ),
    (
        "theme-calculation-leading",
        r#"fn leading(n: number) -> string = `calc(sample.live + ${n}px)`
component App:
  state h = "26px"
  action change:
    h = "sample.live"
  view:
    column font-size=20:
      button "Go" testId="go" press=change
      text "Direct" testId="direct" line-height=leading(4)
      if h != "hidden":
        text "Mounted" testId="mounted" line-height=leading(4)
      text "Live" testId="live" line-height=h
      text "Static" line-height="sample.live"
"#,
        "line-height=leading(4)",
        "line-height=leading(4)",
    ),
    (
        "number-choices",
        r#"fn named(s: string) -> string = `sample.${s}`
component App:
  state tall = true
  action change:
    tall = !tall
  view:
    column font-size=20:
      button "Go" testId="go" press=change
      if true:
        text "Choice" testId="choice" line-height=(tall ? "normal" : "20px")
        text "Fixed" testId="fixed" line-height=named("factor")
"#,
        "named(\"factor\")",
        "named(\"factor\")",
    ),
    (
        "number-leading",
        r#"component App:
  state h = "26px"
  action change:
    h = h == "26px" ? "normal" : (h == "normal" ? " sample.factor " : "26px")
  view:
    column font-size=20:
      button "Go" testId="go" press=change
      text "Direct" testId="direct" line-height=h
      if h != "hidden":
        text "Mounted" testId="mounted" line-height=h
"#,
        "line-height=h",
        "line-height=h",
    ),
    (
        "linked-leading",
        r#"fn leading(n: number) -> string = `calc(${n}rem + 4px)`
component App:
  state h = " calc(2rem + 4px) "
  action change:
    h = h == " calc(2rem + 4px) " ? " sample.heading " : (h == " sample.heading " ? " sample.smallHeight " : (h == " sample.smallHeight " ? "40px" : "calc(3rem + 4px)"))
  action broken:
    h = "40.px"
  view:
    column font-size=20:
      button "Go" testId="go" press=change
      text "Fixed" line-height=leading(2)
      button "Invalid" testId="broken" press=broken
      text "Token" line-height="sample.heading"
      text "Relative" line-height="sample.smallHeight"
      text "Direct" testId="direct" line-height=h
      if h != "hidden":
        text "Mounted" testId="mounted" line-height=h
"#,
        "line-height=leading(2)",
        "line-height=leading(5)",
    ),
    (
        "token-leading",
        r#"component App:
  state h = "small"
  action change:
    h = h == "small" ? "large" : "small"
  view:
    column font-size=20:
      button "Go" testId="go" press=change
      text "Direct" testId="direct" line-height=`sample.${h}Height`
      if h != "hidden":
        text "Mounted" testId="mounted" line-height=`sample.${h}Height`
"#,
        "line-height=`sample.${h}Height`",
        "line-height=`${h}px`",
    ),
    (
        "prefix-leading",
        r#"component App:
  state pad = ""
  action change:
    pad = pad == "" ? " " : ""
  view:
    column font-size=20:
      button "Go" testId="go" press=change
      text "Direct" testId="direct" line-height=`${pad} sample.smallHeight `
      if pad != "hidden":
        text "Mounted" testId="mounted" line-height=`${pad} sample.smallHeight `
"#,
        "line-height=`${pad} sample.smallHeight `",
        "line-height=`${pad}px`",
    ),
    (
        "cleared-leading",
        r#"component App:
  state height = "40px"
  action change:
    height = height == "40px" ? "" : (height == "" ? "40.5px" : (height == "40.5px" ? "NoRMaL" : (height == "NoRMaL" ? "INHERIT" : (height == "INHERIT" ? "18px" : "UnSET"))))
  view:
    column line-height="13px":
      button "Go" press=change testId="go"
      text "A" testId="letter" font-size=20 line-height=height
      if height != "hidden":
        text "B" testId="mounted" font-size=20 line-height=height
"#,
        " line-height=height",
        "",
    ),
    (
        "keyed-leading",
        r#"component App:
  state height = 1.5
  action change:
    height = height + 0.5
  view:
    column:
      button "Go" press=change testId="go"
      for i in range(1) key=i:
        text "A" testId="letter" font-size=20 line-height=height
"#,
        " line-height=height",
        "",
    ),
    (
        "relative-leading",
        r#"component App:
  state height = "40px"
  action change:
    height = height == "40px" ? "1.5REM" : "2rem"
  view:
    column font-size=20:
      button "Go" press=change testId="go"
      text "A" testId="direct" line-height=height
      if height != "":
        text "B" testId="mounted" line-height=height
"#,
        "line-height=height",
        "line-height=`40px`",
    ),
    (
        "responsive-leading",
        r#"component App:
  state capped = true
  action toggle:
    capped = !capped
  view:
    column font-size=11 line-height="min(0.875rem, 16px, 4vw)":
      text "Count" testId="axis"
      text "Fixed" testId="fixed" line-height="13px"
      text "Bound" testId="bound" line-height=(capped ? "min(0.875rem, 16px, 4vw)" : "12px")
      button "Toggle" press=toggle testId="flip"
"#,
        "min(0.875rem, 16px, 4vw)",
        "14px",
    ),
    (
        "responsive-font",
        r#"component App
  view
    column font-size=9
      column font-size="min(1rem, clamp(12px, 3vw, 22px))"
        text "Diary" testId="label"
        text "Entry" testId="entry" font-size="calc(50% + 1px)"
      text "Height" testId="height" font-size="20vh"
"#,
        r#" font-size="min(1rem, clamp(12px, 3vw, 22px))""#,
        "",
    ),
    (
        "route-font",
        include_str!("../../../core-plan/tests/fixtures/route-font.contract"),
        r#"top(nav).name == "home""#,
        "true",
    ),
    (
        "prefix-rows",
        include_str!("../../../core-plan/tests/fixtures/prefix-rows.contract"),
        "code.startsWith(typed)",
        "code == typed",
    ),
    ("caption", "component App:\n  view:\n    view direction=\"rtl\":\n      button:\n        text \"Save\" text-align=\"center\"\n", " direction=\"rtl\"", ""),
    (
        "bound-block",
        r#"component App:
  state hidden = false
  action toggle:
    hidden = !hidden
  view:
    view:
      view display=(hidden ? "none" : "block"):
        view height=12
        text "Panel" height=16
      button "Toggle" press=toggle testId="apply"
"#,
        "block",
        "flex",
    ),
    (
        "block-slot",
        r#"component App:
  state shown = "none"
  action toggle:
    shown = (shown == "block" ? "none" : "block")
  view:
    view:
      view display=shown height=24
      button "Toggle" press=toggle testId="apply"
"#,
        "block",
        "flex",
    ),
    (
        "block-option",
        r#"component App:
  state fixed = some(24)
  action toggle:
    fixed = (fixed == none ? some(24) : none)
  view:
    view:
      view display=(match fixed { case some(h) => "block", case none => "none" }) height=24
      button "Toggle" press=toggle testId="apply"
"#,
        "block",
        "flex",
    ),
    (
        "block-region",
        r#"component App:
  state shown = true
  state hidden = false
  action toggle:
    hidden = !hidden
  view:
    view:
      if shown:
        view display=(hidden ? "none" : "block") height=24
      button "Toggle" press=toggle testId="apply"
"#,
        "block",
        "flex",
    ),
    (
        "descriptions-between",
        include_str!("../../../core-plan/tests/fixtures/descriptions-between.contract"),
        "dl:\n        dt:\n          text \"Day\" height=16\n        dd ",
        "view role=\"status\":\n        text \"Day\" height=16\n        view ",
    ),
    (
        "description-clear",
        r#"component App:
  state shown = true
  state clear = false
  action toggle:
    clear = !clear
  view:
    view:
      if shown:
        dl:
          dt:
            text "Day"
          dd margin-left=(clear ? "UNSET" : "12px") testId="detail":
            text "24 h"
      button "Toggle" press=toggle testId="apply"
"#,
        "UNSET",
        "unset",
    ),
    (
        "descriptions",
        r#"source days() -> number[]:
  url "https://rows.example/days"

component App:
  resource entries = days() as shape number[] else empty()
  state shown = true
  action toggle:
    shown = !shown
  view:
    view navigationKey="days" navigationBack="back":
      for day in entries key=day:
        view role="tabpanel" aria-busy=false width=200:
          if shown:
            dl margin-top="unset" margin-bottom="":
              dt:
                text "Day"
              dd margin-left="unset" testId=`detail-${day}`:
                text "24 h"
      button "Toggle" press=toggle testId="apply"
"#,
        "dl margin-top=\"unset\" margin-bottom=\"\":\n              dt:\n                text \"Day\"\n              dd ",
        "view margin-top=\"unset\" margin-bottom=\"\":\n              text \"Day\"\n              view ",
    ),
    (
        "bound-overflow",
        r#"component App:
  state on = true
  action flip:
    on = !on
  view:
    column:
      button "Toggle" press=flip testId="apply"
      scroll testId="port" width=(on ? 100 : 120) height=40 flex-shrink=0 display="flex" flex-direction="row" overflow-x=(on ? "auto" : "scroll") overflow-y="hidden":
        view width=240 height=20 flex-shrink=0
        view width=20 height=20 flex-shrink=0
"#,
        r#"overflow-x=(on ? "auto" : "scroll")"#,
        r#"overflow-x="auto""#,
    ),
    ("columns", "component App\n  view\n    text \"A\" testId=\"a\" disabled=true\n", " disabled=true", ""),
    ("schedule", "component App\n  mutation answer as shape number queue\n  action ask\n    send answer = read(7)\n  view\n    button \"Ask\" press=ask testId=\"apply\"\n", " queue", ""),
    ("state", "component App\n  state a = \"A\"\n  view\n    text a\n", "  state a = \"A\"\n  view\n    text a", "  view\n    text \"A\""),
    ("styles", "component App\n  view\n    text \"A\" width=80\n", " width=80", ""),
    ("hidden-text", "component App\n  view\n    text \"A\" font-size=16 visibility=\"hidden\"\n", " visibility=\"hidden\"", ""),
    (
        "hidden-scroll-text",
        r#"component App:
  state shown = true
  action toggle:
    shown = !shown
  view:
    scroll height=40:
      if shown:
        for i in range(2) key=i:
          text "Reserved" font-size=16 height=24 visibility="hidden"
      button "Toggle" testId="apply" press=toggle
"#,
        " visibility=\"hidden\"",
        "",
    ),
    (
        "hidden-slot-text",
        r##"component App:
  state shown = true
  action toggle:
    shown = !shown
  view:
    scroll height=40:
      column:
        Panel():
          if shown:
            for i in range(2) key=i:
              text "Reserved" font-size=16 height=24 aria-label="Private" background-color="#ffcccc" visibility="hidden"
          button "Toggle" testId="apply" press=toggle
        Panel():
          text "Footer"
component Panel:
  slot
  view:
    column:
      children
"##,
        " visibility=\"hidden\"",
        "",
    ),
    ("binding", "component App\n  state a = 40\n  action resize\n    a = 50\n  view\n    button \"Size\" press=resize testId=\"apply\" width=a\n", "width=a", "width=40"),
    (
        "display-toggle",
        include_str!("../../../core-plan/tests/fixtures/display-toggle.contract"),
        r#"(shown == "flex" ? "none" : "flex")"#,
        r#""none""#,
    ),
    ("paint", "component App\n  view\n    view width=80 background-color=\"red\"\n", " background-color=\"red\"", ""),
    ("root-font", "component App\n  state on = false\n  action size\n    on = !on\n    setRootFontSize(\"135%\")\n  view\n    column font-size=10\n      text \"Label\" width=\"2rem\"\n      button \"Size\" press=size testId=\"apply\"\n", "    setRootFontSize(\"135%\")\n", ""),
    ("borders", "component App\n  view\n    view width=80 border-top-width=2 border-top-style=\"solid\"\n", " border-top-style=\"solid\"", ""),
    ("words", "component App\n  view\n    text \"A\" testId=\"a\" role=\"status\"\n", " role=\"status\"", ""),
    (
        "lists",
        r#"component App:
  state full = true
  action toggle:
    full = !full
  view:
    view:
      button "Toggle" press=toggle testId="apply"
      list listStyle="none" height=64 testId="port":
        view height=(full ? "100%" : "0%")
        view height=(full ? "12.5%" : "75%")
        text "A" role="status"
"#,
        r#"list listStyle="none""#,
        r#"scroll appearance="none""#,
    ),
    ("button-frame", "component App\n  state a = \"x\"\n  action go\n    a = a\n  view\n    view\n      button \"Go\" press=go\n      button press=go appearance=\"none\"\n        text \"go\"\n", "      button press=go appearance=\"none\"\n        text \"go\"\n", ""),
    // Keep literal order so only the display expression changes its bytecode.
    (
        "optional-display",
        include_str!("../../../core-plan/tests/fixtures/optional-display.contract"),
        r#"(match fixed { case some(h) => "flex", case none => "none" })"#,
        r#"(fixed != none ? "flex" : "none")"#,
    ),
    ("flex", "component App\n  view\n    view display=\"flex\" width=80\n      view height=4\n", "flex", "block"),
    ("grid", "component App\n  view\n    view display=\"grid\" width=80\n      view height=4\n", "grid", "block"),
    (
        "grid-rem",
        r#"component App:
  view:
    column font-size=10:
      view display="grid" width=200 grid-template-columns="min(5rem, 50%)":
        view height=20 testId="card"
"#,
        "5rem",
        "85px",
    ),
    (
        "adaptive-grid",
        r#"component App
  state centered = true
  action toggle
    centered = !centered
  view
    column padding-left="env(safe-area-inset-left)"
      Cards(min=160, id="large", center=centered)
      Cards(min=140, id="small", center=centered)
      button "Toggle" testId="toggle" press=toggle

component Cards
  props
    min: number
    id: string
    center: bool
  view
    view display="grid" grid-template-columns=`repeat(auto-fill, minmax(${min}px, 1fr))` gap=14 justify-items=(center ? "center" : "start")
      view width="100%" max-width=320 aspect-ratio=1 testId=id
      view width="100%" max-width=320 aspect-ratio=1
"#,
        r#"justify-items=(center ? "center" : "start")"#,
        "",
    ),
    (
        "grid-choice-only",
        "component App:\n  state wide = false\n  view:\n    view display=\"grid\" grid-template-columns=(wide ? \"1fr 1fr\" : \"1fr\"):\n      view height=4\n",
        "1fr 1fr",
        "2fr 1fr",
    ),
    (
        "grid-between",
        r#"component App:
  state shown = true
  state wide = false
  state panel = "flex"
  action flip:
    panel = (panel == "flex" ? "none" : "flex")
  action toggle:
    wide = !wide
  view:
    view:
      if shown:
        view height=2
      view display=panel height=24
      view:
        view display="grid" width=100 grid-template-columns=(wide ? "1fr 1fr" : "1fr"):
          view height=4
          view height=4
      if shown:
        view height=2
      button "Flip" press=flip testId="flip"
      button "Move" press=toggle testId="apply"
"#,
        "!wide",
        "wide",
    ),
    (
        "grid-region",
        r#"component App:
  state shown = true
  state wide = false
  action toggle:
    wide = !wide
  view:
    view:
      if shown:
        view display="grid" width=100 grid-template-columns=(wide ? "1fr 1fr" : "1fr"):
          view height=4
          view height=4
      button "Move" press=toggle testId="apply"
"#,
        "!wide",
        "wide",
    ),
    (
        "grid-columns",
        include_str!("../../../core-plan/tests/fixtures/grid-columns.contract"),
        "100px 60px",
        "80px 80px",
    ),
    (
        "grid-lines",
        include_str!("../../../core-plan/tests/fixtures/grid-lines.contract"),
        "grid-column=(right ? 2 : 1)",
        "grid-column=(right ? 3 : 1)",
    ),
    (
        "viewport-minima",
        "component App\n  view\n    view width=\"100%\" height=\"100%\" min-width=0 min-height=0\n      view position=\"absolute\" right=0 bottom=0 width=20 height=20\n",
        " min-width=0 min-height=0",
        "",
    ),
    ("style-value", "component App\n  view\n    view background-color=\"blue\"\n", "blue", "red"),
    ("body", "component App\n  state a = \"x\"\n  action go\n    a = a\n  view\n    text a.toUpperCase()\n", "toUpperCase", "toLowerCase"),
    (
        "display-prefix-suffix",
        include_str!("../../../core-plan/tests/fixtures/display-prefix-suffix.contract"),
        "startsWith",
        "endsWith",
    ),
    (
        "silent-cue",
        include_str!("../../../core-plan/tests/fixtures/silent-cue.contract"),
        "query.isEmpty()",
        r#"query == """#,
    ),
    // Select both solvers so the missing guard is the only reason for refusal.
    (
        "display-length",
        r##"component App:
  state query = "a"
  action toggle:
    query = (query.length == 0 ? "a" : "")
  view:
    view display="grid":
      view height=24 display=(query.length > 0 ? "flex" : "none")
      button "Toggle" display="block" press=toggle testId="apply"
      text (query.length > 0 ? "#123456" : "none")
"##,
        "query.length > 0",
        r#"query != """#,
    ),
    (
        "display-index-of",
        include_str!("../../../core-plan/tests/fixtures/display-index-of.contract"),
        "indexOf(name) == 2",
        "includes(name)",
    ),
    (
        "display-includes",
        include_str!("../../../core-plan/tests/fixtures/display-includes.contract"),
        "filter.includes",
        "!filter.includes",
    ),
    ("routes", "routes nav\n  tab home \"/\" render=build\n\ncomponent App\n  state a = \"x\"\n  action go\n    a = a\n  view\n    text a\n", "routes nav\n  tab home \"/\" render=build\n\n", ""),
    ("clips", "component App\n  view\n    scroll height=40\n      view height=100\n", "scroll", "view"),
    ("theme", "component App\n  view\n    text \"A\" color=\"ink\"\n", "color=\"ink\"", "color=\"#123456\""),
    ("regions", "component App:\n  state on = true\n  action flip:\n    on = !on\n  view:\n    view:\n      if on:\n        text \"shown\"\n", "      if on:\n        text", "      text"),
    ("kept", "component App\n  state rows = [\"a\", \"b\"]\n  action add\n    rows = [\"c\", \"a\", \"b\"]\n  view\n    view\n      for row in rows key=row\n        text row\n", "      for row in rows key=row\n        text row", "      if true\n        text \"a\""),
    ("data", "component App\n  resource answer = read() as shape number\n  state a = \"x\"\n  action go\n    a = a\n  view\n    text a\n", "  resource answer = read() as shape number\n", ""),
    ("fetch", "source read() -> number:\n  url \"https://source.example/answer\"\n\ncomponent App:\n  resource answer = read() as shape number\n  view:\n    text \"${answer}\"\n", "source read() -> number:\n  url \"https://source.example/answer\"\n\n", ""),
    ("send", "component App\n  state sent = false\n  resource item = load() as shape number\n  mutation answer as shape number\n  action ask\n    send answer = read(7)\n  view\n    column\n      button \"Send\" press=ask testId=\"apply\"\n      text \"${item}\"\n", "    send answer = read(7)", "    sent = true"),
    ("call-send", "component App\n  mutation answer as shape number\n  action ask\n    send answer = read(7)\n  view\n    column\n      button \"Send\" press=ask testId=\"apply\"\n      text \"go\"\n", "component App", "source read(n: number) as shape number\n  url \"https://source.example/{n}\"\n\ncomponent App"),
    ("baked", "component App\n  view\n    view width=\"0.875em\" background-color=\"red\"\n", "width=\"0.875em\"", "width=40"),
    ("bound-paint", "component App\n  state a = \"x\"\n  action go\n    a = (a == \"x\" ? \"y\" : \"x\")\n  view\n    column\n      button \"Edit\" press=go testId=\"apply\"\n      view width=(a == \"x\" ? 20 : 40) background-color=(a == \"x\" ? \"red\" : \"blue\")\n", "background-color=(a == \"x\" ? \"red\" : \"blue\")", "background-color=\"red\""),
    ("bound-box", "component App\n  state a = \"x\"\n  action go\n    a = (a == \"x\" ? \"y\" : \"x\")\n  view\n    column\n      button \"Edit\" press=go testId=\"apply\"\n      view width=(a == \"x\" ? 20 : 40) background-color=(a == \"x\" ? \"red\" : \"blue\")\n", "width=(a == \"x\" ? 20 : 40)", "width=20"),
    ("bound-value", "component App\n  state a = \"x\"\n  action go\n    a = (a == \"x\" ? \"y\" : \"x\")\n  view\n    column\n      button \"Edit\" press=go testId=\"apply\"\n      view background-color=(a == \"x\" ? \"red\" : \"blue\")\n", "\"blue\"", "\"green\""),
    (
        "display-at",
        include_str!("../../../core-plan/tests/fixtures/display-at.contract"),
        "items.at(index)",
        "first(items)",
    ),
    (
        "display-first",
        include_str!("../../../core-plan/tests/fixtures/display-first.contract"),
        "first(items)",
        r#"(items.isEmpty() ? none : some("shop"))"#,
    ),
    (
        "display-empty",
        r#"component App:
  state query = " "
  action edit:
    query = (query == " " ? "train" : " ")
  view:
    column:
      view height=24 display=(query.trim().isEmpty() ? "flex" : "none")
      button "Edit" press=edit testId="apply"
"#,
        "query.trim()",
        "query",
    ),
    ("metric", "component App\n  view\n    view width=\"1.125em\" margin-left=\"0.875em\"\n", "margin-left=\"0.875em\"", "margin-left=3"),
    (
        "offset-basis",
        r#"component App:
  state tall = false
  action grow:
    tall = !tall
  view:
    view height=(tall ? 80 : 40):
      view height=8
      view position="relative" top=(tall ? "50%" : "10%") height=8
      view top=(tall ? "25%" : "10%") height=8
      button "Grow" press=grow testId="apply"
"#,
        r#"view height=8
      view position="relative" top="#,
        r#"view height=8 position="relative"
      view top="#,
    ),
    ("edge-binding", "component App:\n  state a = true\n  action flip:\n    a = !a\n  view:\n    column:\n      button \"Edit\" press=flip testId=\"apply\"\n      view width=(a ? 20 : 40) border-top-width=(a ? 2 : 4) border-top-style=\"solid\"\n", "border-top-width=(a ? 2 : 4)", "border-top-width=2"),
    ("named", "component App\n  view\n    text \"A\" font-size=\"-exact-title1\"\n", "\"-exact-title1\"", "27"),
    ("fixed-paint", "component App\n  view\n    view width=\"0.875em\" background-color=\"red\"\n", " background-color=\"red\"", ""),
];

fn themed(output: &Path, name: &str, source: &str, forma: &str) -> Plan {
    let folder = output.join(format!("selection-{name}"));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("app.forma"), forma).unwrap();
    contract::compile_path_source(&folder.join("app.contract"), source)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

pub fn length_aliases(output: &Path) -> [(&'static str, Plan); 3] {
    let card = include_str!("../../fixtures/length-alias/app.contract").replace(
        "column ",
        r#"column width="100%" height="100%" box-sizing="border-box" padding-left="card.inset" "#,
    );
    let direct = card
        .replace("corner.card", "radius.lg")
        .replace("card.inset", "space.xs");
    let design = include_str!("../../fixtures/length-alias/app.forma");
    let theme = format!("{design}  card.inset: length = space.xs\n");
    let overridden = format!("{theme}  radius.lg: length = 18px\n");
    let variant = |name, forma: &str| (name, themed(output, name, &card, forma));
    [
        ("direct", contract::compile(&direct).unwrap()),
        variant("alias", &theme),
        variant("override", &overridden),
    ]
}

pub fn compile(output: &Path, name: &str, variant: &str, source: &str) -> Plan {
    let forma = match (name, variant) {
        ("theme", "with") => Some("forma themed\n\ntheme\n  ink = #123456 scheme=fixed\n"),
        ("metric-leading", "with") => Some("forma sample\n\ntheme\n  sample.live: length = 32px\n"),
        ("metric-leading", _) => Some("forma sample\n\ntheme\n  sample.live: length = 31px\n"),
        ("theme-calculation-leading", "with") => Some("forma sample\n\ntheme\n  sample.live: length = 1.5rem\n"),
        ("theme-calculation-leading", _) => Some("forma sample\n\ntheme\n  sample.live: length = 31px\n"),
        ("number-leading" | "number-choices", "with") => Some(
            "forma sample\n\ntheme\n  normal: number = 1.5\n  sample.factor: number = 1.25\n",
        ),
        ("number-choices", _) => Some(
            "forma sample\n\ntheme\n  normal = #123456 scheme=fixed\n  sample.factor: number = 1.25\n",
        ),
        ("number-leading", _) => Some("forma sample\n\ntheme\n  normal = #123456 scheme=fixed\n"),
        ("linked-leading" | "token-leading" | "prefix-leading", _) => Some(
            "forma sample\n\ntheme\n  sample.heading: length = 26px\n  sample.smallHeight: length = 1.5rem\n  sample.largeHeight: length = 2rem\n",
        ),
        _ => None,
    };
    match forma {
        Some(design) => themed(output, name, source, design),
        None => contract::compile(source).unwrap_or_else(|e| panic!("{name}: {e:?}")),
    }
}
