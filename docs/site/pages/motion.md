# Motion and gestures

A style value is the target, and motion says how the view reaches it. `transition` animates a change from one value to the next, `keyframes` play a sequence of values, and `gesture` lets a finger move a view directly.

In the host tables (covering the five hosts `exact check` runs on, leaving out Windows), "Yes" means the host plays it, "Refused" means `exact check` refuses it, and "Not yet" means that `exact check` accepts it but the host does not play it yet. [Contract elements and styles on the web](../../@main/web/ELEMENTS-AND-STYLES.md) lists what the web prints for each style.

## Animate a change with `transition`

`transition` takes the CSS shorthand: a property, a duration, an easing and an optional delay, with a comma between entries. When `picked` changes, the box fades and grows to its new values over 200 ms.

```contract
component Card:
  state picked = false
  action toggle:
    picked = !picked
  view:
    column padding=16 gap=12:
      button "Pick" press=toggle
      box width=80 height=80 border-radius=12 background-color="AccentColor"
        opacity=(picked ? 1 : 0.4)
        scale=(picked ? 1.2 : 1)
        transition="opacity 200ms ease, scale 200ms ease"
```

- **Properties:** `translate`, `scale`, `rotate`, `opacity`, `color`, `background-color`, `border-color` and each side, `-exact-tint-color`, `box-shadow`, a numeric `height`, and the SVG properties `fill`, `stroke`, `stroke-dashoffset`, `r`, `cx`, `cy`, `x`, `y`, `rx`, `ry` and `d`. Layout properties such as `width`, `margin` and `gap` are refused with `lower-attr-value`: use `-exact-layout-transition` for them.
- **Easings:** `linear`, `ease`, `ease-in`, `ease-out`, `ease-in-out`, `step-start`, `step-end`, `cubic-bezier()`, `steps()`, `linear()` and `-exact-spring()`.
- A node takes at most 8 transitions, each with its own duration, easing and delay. Interrupting and reversing one follow the CSS Transitions rules.
- A bound value, such as `transition=(still ? "none" : "opacity 200ms ease")`, turns a transition on and off. Android refuses it (`style-binding.computed`).
- Duration and easing tokens from `app.forma` can stand in for durations and easings here and in `animation` (see [Design tokens with Forma](forma.md)).

| Transition | Web | iOS | macOS | Android | Linux |
| --- | --- | --- | --- | --- | --- |
| `scale` | Yes | Yes | Yes | Yes | Refused |
| `opacity`, `background-color` | Yes | Yes | Yes | Not yet | Refused |
| `translate` | Refused | Yes | Yes | Not yet | Refused |
| `height` | Yes | Yes | Refused | Not yet | Refused |
| A bound `rotate` | Yes | Yes | Refused | Refused | Refused |
| `color`, `box-shadow` | Yes | Refused | Refused | Not yet | Refused |
| `steps()` or `linear()` easing | Yes | Refused | Refused | Not yet | Refused |

- The web refuses a node whose only bound styles are `opacity`, `background-color` or `color` (`web.static-required`), and accepts it when it also binds `scale`, as the card does. macOS animates `scale` only when the box keeps its size.
- Android jumps to the new value for every property but `scale`. An entry with a property or easing it does not play ends the list: the entries after it are lost. Linux plays one transition: a literal `height` transition on a [sheet](#resize-a-sheet).

## Springs

`-exact-spring(stiffness, damping, mass)` is an easing for `transition`, as in `transition="scale -exact-spring(180, 12, 1)"`. With no arguments it uses `100, 10, 1`. Otherwise, give all three: stiffness and mass above 0, and damping of 0 or more.

- A spring takes no duration: its stiffness, damping and mass decide how long it runs, until its displacement and speed are both below 0.001 or 10 seconds pass. `scale 300ms -exact-spring()` is refused with `lower-attr-value`. To delay a spring, write `0s` and then the delay: `opacity 0s -exact-spring() 200ms`.
- `animation` refuses a spring (`lower-attr-value`), and `-exact-layout-transition` takes one.
- The web turns a spring into CSS `linear()` stops, and refuses a curve that needs more than 8,192 segments. iOS and macOS run a `CASpringAnimation`. Android runs springs on `scale` and on layout transitions. Linux refuses them.

## Play a sequence with `keyframes`

A `keyframes` block lists steps: `from`, `to`, a percentage, or a list such as `0%, 100%`, each followed by styles and an optional `animation-timing-function`. `animation` plays it with the CSS shorthand, such as `pulse 1.6s ease-in-out 200ms 3 alternate both`. A bound choice with `"none"` starts and stops it.

```contract
keyframes breathe:
  0%, 100% opacity=1
  50% opacity=0.4

component Save:
  state saving = true
  action toggle:
    saving = !saving
  view:
    column padding=16 gap=12:
      button "Save" press=toggle
      text "Saving" animation=(saving ? "breathe 1.6s ease-in-out infinite" : "none")
```

- A node takes at most 8 animations, and a rule at most 32 keyframes. Use a literal animation string or choose between complete strings as above. The web, iOS, macOS, Android and Linux refuse a computed delay such as one calculated from a row's index.
- Android checks entry and exit animations and press feedback (`:active` or `-exact-press-opacity`). It shows the resting styles and runs the press action without playing those effects.
- The web prints CSS `@keyframes` that the browser runs, so a page with only constant animations can ship no JavaScript. iOS animates `opacity`, `translate`, `scale`, `rotate` and `background-color` tracks. macOS plays `opacity`, `translate` and planar `rotate` tracks. Linux refuses an app that declares any `keyframes`.

## Exit and layout animations

`-exact-exit-animation` names a `keyframes` rule to play when an `if` branch or a `for` row is removed. The element leaves the layout at once and takes no more input. The animation must end: `infinite` or `paused` is refused with `lower-exit-endless`. `-exact-layout-transition` takes a duration and an easing, or a spring. When a state change moves a box or changes its size, the box animates to its new place and size, and its children take their final layout at once.

```contract
keyframes leave:
  to opacity=0

component Banner:
  state shown = true
  action toggle:
    shown = !shown
  view:
    column padding=16 gap=8:
      button "Toggle" press=toggle
      if shown:
        text "Update ready" -exact-exit-animation="leave 200ms ease-in both"
      box width=48 height=48 background-color="AccentColor"
        margin-left=(shown ? 0 : 100)
        -exact-layout-transition="320ms ease"
```

| Style | Web | iOS | macOS | Android | Linux |
| --- | --- | --- | --- | --- | --- |
| `-exact-exit-animation` | Refused | Yes | Yes | Not yet | Refused |
| `-exact-layout-transition` | Refused | Yes | Yes | Yes | Refused |

- macOS supports the same tracks on entry and exit. iOS skips an exit animation under Reduce Motion, when the view is not in a window, and when the element is in a screen that is closing or under an alert.
- Android plays a layout transition only on an element with no children, such as the `box` above, and refuses it elsewhere with `value.style.layout_transition`. `sharedElement` passes `exact check` on iOS, macOS and Android, but no host animates it yet.

## Press feedback

An `:active` block with `scale` and a `transition` shrinks a button while it is held. `-exact-press-haptic` plays `selection`, `impact-light`, `impact-medium`, `impact-heavy`, `impact-soft` or `impact-rigid` as the press starts: iOS on touch-down, and the web with `navigator.vibrate`. The button uses `appearance="none"`, a bare box (see [controls](controls.md)). A `:hover` block on a native button is refused with `lower-state-target`.

```contract
component Counter:
  state n = 0
  action add:
    n = n + 1
  view:
    button appearance="none" press=add -exact-press-haptic="impact-light":
      transition="scale 120ms ease-out"
      :active:
        scale=0.97
      text `Added ${n}`
```

| Feedback | Web | iOS | macOS | Android | Linux |
| --- | --- | --- | --- | --- | --- |
| `:active` with `scale` | Refused | Yes | Refused | Not yet | Refused |
| `-exact-press-haptic` | Yes | Yes | Refused | Refused | Refused |
| `:hover` or `:focus-visible` with `scale` | Yes | Refused | Refused | Refused | Refused |

## Respect reduced motion

Read the person's preference from the `exactViewport()` resource and choose values from it. This view skips its entrance when the person asks for less motion.

```contract
keyframes rise:
  from opacity=0

type Media = {
  prefersReducedMotion: bool,
}

component Welcome:
  resource media = exactViewport() as shape Media
  derive still = media.prefersReducedMotion
  view:
    column padding=16 gap=8 animation=(still ? "none" : "rise 320ms ease-out both"):
      text "Welcome"
```

- **Web** reports the preference. Transitions and animations keep their timing, so switch them with the resource. Gesture springs ignore it. `when env.reducedMotion:` in a `style` block also works on the web, and the other hosts refuse it with `resources.transient`.
- **iOS** reports Reduce Motion. With it on, transitions jump to their end, keyframes and exit animations are skipped, and press feedback is instant. Gesture springs still play.
- **macOS** always reports `false` from `exactViewport()`. With Reduce motion on, transitions jump to their end and the host skips keyframe and exit playback. A finite animation with `forwards` or `both` fill keeps its final value.
- **Android** always reports `false`. With Remove animations on, `scale` and layout transitions jump to their end.
- **Linux** always reports `false`, and refuses this example for its `keyframes`. With GTK animations off, a sheet skips its settle.

## Gestures

`gesture="..."` declares how a finger moves an element. The value is a literal string of clauses separated by `;`, and a combinator joins two clauses by their index, counting from 0. On an element with children, write `gesture` and its handlers as indented lines inside its block, as the [sheet](#resize-a-sheet) does. Every value a gesture action receives is a `number`. A parameter of another type is refused with `analyze-handler-type`.

```contract
component Photo:
  state x = 0
  state y = 0
  state zoom = 1
  action place(nx: number, ny: number, scale: number, vx: number, vy: number, vscale: number):
    x = nx
    y = ny
    zoom = scale
  action reset:
    zoom = 1
  view:
    column padding=16 overflow="hidden":
      box width=200 height=120 background-color="AccentColor"
        gesture="photo-transform(min-scale=1, max-scale=4); tap(taps=2); simultaneous(0, 1)"
        transformrelease=place
        dblclick=reset
        translate=`${x}px ${y}px`
        scale=zoom
```

| Clause, with its defaults (times in seconds) | Handler | The action receives |
| --- | --- | --- |
| `swipe(right\|left\|both, knee=64, resistance=0.2, commit=…, scroll=directional)` | `swiperight`, `swipeleft` | Nothing |
| `detents(translate, d0, d1, ..., resistance=0.2, scroll=directional)` | `detentrelease` | Target, velocity |
| `detents(height, d0, d1, ...)`, `height-drag(min=0, max=600, detents=a b c, scroll=block)` | `heightrelease` | Height, velocity |
| `photo-transform(min-scale=1, max-scale=4, cx=0, cy=0, scroll=block)` | `transformrelease` | x, y, scale, and their three velocities |
| `tap(taps=1, slop=4, max-duration=0.35, gap=0.30)` | `dblclick`, with `taps` of 2 to 5 | Nothing |
| `long-press(duration=0.4, slop=10, scroll=block)` | `longpress` | Nothing |
| `pan(x\|y\|any, slop=4, pointers=1)` | `panrelease` | Horizontal and vertical velocity |
| `pinch(min-delta=0.05)`, `rotate(min-deg=5)` | None yet | |

On the web, iOS and Android, `swipe(...)` yields to system Back if the drag starts 20 logical pixels or less from the viewport's leading edge (left in left-to-right layouts, right in right-to-left layouts). Even on a left-to-right web page with no navigation stack, a drag from `x = 20` yields and one from `x = 21` can trigger the handler. Extend narrow swipe targets beyond that strip.

- **Combinators:** `simultaneous(i, j)`, `exclusive(i, j)`, `sequence(i, j)` (or `sequence(i, j, gap=0.25)`) and `require-failure(i, j)`. Without `gap`, `sequence(i, j)` unlocks `j` as soon as `i` begins, so `long-press(duration=0.35); pan; sequence(0, 1)` is a hold and then a drag without lifting. With `gap`, `j` unlocks after `i` ends and must start within `gap` seconds.
- **Scroll:** `scroll=` takes `yield`, `block`, `simultaneous`, `directional` or `handoff`, and sets how the gesture shares a touch with an enclosing scroll view.
- **Limits:** 16 detents in a clause, 16 touches at once, and `sequence` and `require-failure` chains at most 8 deep. On release, the host settles the element with its own spring (stiffness, damping, mass): 300, 32, 1 on iOS, 320, 34, 1 on Android and 280, 30, 1 on the web.

The web runs gestures in a WebAssembly runtime, `motion.wasm`. A release can supply the `web-motion` part. In a checkout, `exact check web` and web builds reuse a compatible runtime or build it offline with Cargo for `wasm32-unknown-unknown`. You can also set `EXACT_WEB_MOTION_WASM` to a matching `exact_web_motion.wasm`. See [Publish gestures](../../@main/web/AUTHORING.md#publish-gestures).

On iOS, gestures require a standalone app build. The shared Simulator host omits them. Android runs every clause with the system's touch slop. macOS accepts gestures but does not deliver them yet.

Linux accepts five literal shapes on a container, and refuses others with "Linux needs a supported literal gesture on each target": `photo-transform(...); tap(taps=2); simultaneous(0, 1)`, `long-press(...); pan; sequence(0, 1)`, a single `swipe(...)`, `height-drag(...)` with block scrolling, and `detents(translate, ..., scroll=handoff)`.

## Drag handles

### Resize a sheet

A handle is an element that drags an ancestor, the target, which has a literal `id` that the handle names. For a sheet, the target has a numeric `height` bound to state and `box-sizing="border-box"`. The handle has `heightDragFor` and `heightrelease`, whose action receives the height and its velocity.

```contract
component Sheet:
  state sheetPx = 200
  action release(height: number, velocity: number):
    sheetPx = height
  view:
    column padding=16:
      column id="sheet" height=sheetPx box-sizing="border-box" background-color="AccentColor":
        transition="height 250ms ease-out"
        column heightDragFor="sheet" heightrelease=release touch-action="none" aria-label="Resize the sheet":
          text "Drag to resize"
```

- **Web:** the drag starts after more than 4 px of mostly vertical movement, and a cancelled drag sends no release. The height settles with the target's own `transition`, timed or spring.
- **iOS:** a downward drag that starts in a list resizes the sheet once the list is at its top. `detents(..., scroll=handoff)` passes one touch between a list and a sheet.
- **Android** blocks scrolling during the drag. **macOS** refuses the `height` transition (`value.style.transition`) and does not deliver the drag yet. On **Linux**, the handle needs `touch-action="none"`, and the sheet takes at most one literal `height` transition, which plays on release.

### Move and zoom a photo

Put the moving element inside a clipping box, and a handle with `transformDragFor` inside the moving element. Both the clipping parent and the moving target must be plain views (`column` or `box`) with zero padding and zero border: the clipping parent sets `overflow="hidden"`, and the target sets `width="100%"`, `height="100%"` and `box-sizing="border-box"` (`lower-transform-drag-ineligible` warns when any of these are missing). The handle needs two actions: `transformgeometry` receives the clip's and the photo's width and height, on mount and on resize, and `transformrelease` receives x, y, scale and their three velocities. Without both, it is refused with `lower-transform-drag-handlers`.

```contract
component PhotoZoom:
  state x = 0
  state y = 0
  state zoom = 1
  state clipW = 0
  action measure(cw: number, ch: number, pw: number, ph: number):
    clipW = cw
  action place(nx: number, ny: number, scale: number, vx: number, vy: number, vscale: number):
    x = nx
    y = ny
    zoom = scale
  view:
    column width="100%" height=240 overflow="hidden" padding=0 border-width=0:
      column id="photo" width="100%" height="100%" box-sizing="border-box" padding=0 border-width=0:
        translate=`${x}px ${y}px`
        scale=zoom
        column transformDragFor="photo" transformgeometry=measure transformrelease=place touch-action="none" aria-label="Drag photo":
          box width="100%" height="100%" background-color="AccentColor"
```

For the release alone, put `gesture="photo-transform(...)"` on the moving element, as in [Gestures](#gestures). The web, iOS and Android deliver the drag, macOS does not deliver it yet, and Linux refuses it.

`touch-action` differs by host. The web prints every CSS value, and sets its own value on a gesture element or a drag handle. iOS takes `auto`, `none`, `pan-x` and `pan-y`, which choose the pans an enclosing scroll view can take, and refuses `manipulation` and `pinch-zoom` with `host.ios.node.N.style.touch_action`. On Android, `none`, `pan-x` and `pan-y` narrow the axes an enclosing scroll view can take. macOS uses it to pick the axis of a `pan=` mouse drag. Linux takes only `none`, and only on a `heightDragFor` or `reorderFor` handle.

## Haptic patterns on iOS

On iOS, `apple.haptics` in `app.json` binds a cue to a Core Haptics pattern, an AHAP file under `haptics/`. The pattern plays wherever its cue plays: a `haptic` action, a press haptic, a gesture or a game. The other hosts ignore `apple.haptics`.

```json
{
  "name": "snap",
  "app": { "id": "org.example.snap", "name": "snap" },
  "apple": { "haptics": { "impact-rigid": "haptics/snap.ahap" } }
}
```

Gestures play cues on iOS: a swipe plays `impact-rigid` when it passes its knee, a drag plays `selection` at each detent, and a long press plays `impact-medium` as it begins. So this binding plays `snap.ahap` each time a `swipe(...)` gesture passes its knee. Android plays its own system haptics at these moments, and the web plays none.

The cue keys are `selection`, `impact`, `impact-light`, `impact-medium`, `impact-heavy`, `impact-soft`, `impact-rigid`, `success`, `warning` and `error`. `impact` means `impact-medium`, so bind only one of the two. `exact check ios` reports these problems under `apple.haptics`: a key that is not a cue, a path that is not a relative `.ahap` path under `haptics/` or that is a symlink, an app with no haptic action, press haptic, gesture or game to play its cues, and a malformed pattern.

A pattern is `Version` 1.0 with at least one event. Event types are `HapticTransient`, `HapticContinuous`, `AudioContinuous` and `AudioCustom`. A `HapticContinuous` event lasts more than 0 and at most 30 seconds, and `ParameterCurve` points are in time order. Trailing commas are allowed. iOS plays the UIKit feedback instead of the pattern on the Simulator, on hardware without haptics, when playback fails, and when 32 cues are already waiting. Patterns stop when the scene goes inactive.

## Refusals

| Id | Hosts | When |
| --- | --- | --- |
| `lower-attr-value` | All | A `transition` names a layout property, has more than 8 entries or gives a spring a duration, or an `animation` uses a spring. |
| `lower-gesture-spec` | All | A `gesture` string does not parse. |
| `lower-gesture-handler` | All | A gesture handler has no matching clause, such as `swiperight` on `swipe(left)`, or `pan=` sits beside `detents(...)`. |
| `web.static-required` | Web | An exit animation, a layout transition, an `:active` scale, a `translate` transition, or a node whose only bound styles are `opacity`, `background-color` or `color`. |
| `value.style.transition` | iOS, macOS | A transition property or easing the host does not animate. |
| `value.style.layout_transition` | Android | A layout transition on an element with children. |
| `value.style.press_haptic` | macOS, Android, Linux | `-exact-press-haptic`. |
| `style-binding.computed` | iOS, Android, Linux | A computed `animation` value on iOS, or a bound `transition` on Android and Linux. |
| `host.android.animation` | Android | The build cannot determine every value of `animation` or `-exact-exit-animation`. Choose a complete literal in each branch or omit the property. |
| `resources.transient` | iOS, macOS, Android, Linux | `when env.reducedMotion:` in a `style` block. |
| `table.looks` | iOS, macOS, Android, Linux | A `:hover` or `:focus-visible` style. |
| `host.macos.keyframe-animations` | macOS | An entry or exit animation uses an unsupported track, such as `scale` or `background-color`. |

An id appears in the finding's message or in its `actual` field. Linux reports some refusals as plain messages, such as "unsupported Linux style Transition".
