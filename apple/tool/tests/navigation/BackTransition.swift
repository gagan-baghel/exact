import UIKit

final class BackTransition: NSObject, UIViewControllerTransitionCoordinator {
  typealias Callback = (UIViewControllerTransitionCoordinatorContext) -> Void
  let from, to: UIViewController
  let initiallyInteractive: Bool
  let isAnimated = true
  let isInterruptible = true
  let presentationStyle = UIModalPresentationStyle.none
  let completionCurve = UIView.AnimationCurve.easeInOut
  let completionVelocity: CGFloat = 1
  let percentComplete: CGFloat = 0.25
  var transitionDuration: TimeInterval = 0.3
  let targetTransform = CGAffineTransform.identity
  let containerView = UIView()
  var isCancelled = false
  var isInteractive: Bool { initiallyInteractive && !isCancelled }
  var animations: [Callback] = []
  var changes: [Callback] = []
  var completions: [Callback] = []
  init(from: UIViewController, to: UIViewController, interactive: Bool) {
    self.from = from
    self.to = to
    initiallyInteractive = interactive
  }
  func viewController(forKey key: UITransitionContextViewControllerKey) -> UIViewController? {
    key == .from ? from : to
  }
  func view(forKey key: UITransitionContextViewKey) -> UIView? { nil }
  func animate(alongsideTransition animation: Callback?, completion: Callback?) -> Bool {
    if let animation { animations.append(animation) }
    if let completion { completions.append(completion) }
    return true
  }
  func animateAlongsideTransition(in view: UIView?, animation: Callback?, completion: Callback?)
    -> Bool
  {
    animate(alongsideTransition: animation, completion: completion)
  }
  func notifyWhenInteractionEnds(_ handler: @escaping Callback) {}
  func notifyWhenInteractionChanges(_ handler: @escaping Callback) {
    changes.append(handler)
  }
}
