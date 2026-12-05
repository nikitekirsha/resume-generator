import Cocoa
import FlutterMacOS

class MainFlutterWindow: NSWindow {
  /// Where Dart asked for the traffic lights, in points: the height of the title bar they are
  /// centred in, the left edge of the first light, a light's diameter and the distance between
  /// the centres of two lights.
  private struct WindowButtonsPlace {
    let barHeight: CGFloat
    let left: CGFloat
    let diameter: CGFloat
    let spacing: CGFloat
  }

  private var windowButtonsPlace: WindowButtonsPlace?

  override func awakeFromNib() {
    // Dart does not receive the command line on macOS unless the runner forwards it: the Fill a
    // form window is this application started with `--fill-form <resume id> --folder <folder>`.
    let project = FlutterDartProject()
    project.dartEntrypointArguments = Array(CommandLine.arguments.dropFirst())
    let flutterViewController = FlutterViewController(project: project)
    let windowFrame = self.frame
    self.contentViewController = flutterViewController
    self.setFrame(windowFrame, display: true)

    RegisterGeneratedPlugins(registry: flutterViewController)
    listenForWindowButtons(flutterViewController.engine.binaryMessenger)

    super.awakeFromNib()
  }

  /// Dart draws a title bar taller than the system's, so it says where the traffic lights go.
  /// The system puts them back when the window resizes or leaves full screen; they are placed
  /// again then.
  private func listenForWindowButtons(_ messenger: FlutterBinaryMessenger) {
    let channel = FlutterMethodChannel(name: "resume_generator/window", binaryMessenger: messenger)
    channel.setMethodCallHandler { [weak self] call, result in
      guard call.method == "placeWindowButtons",
        let arguments = call.arguments as? [String: Double],
        let barHeight = arguments["barHeight"],
        let left = arguments["left"],
        let diameter = arguments["diameter"],
        let spacing = arguments["spacing"]
      else {
        result(FlutterMethodNotImplemented)
        return
      }
      self?.windowButtonsPlace = WindowButtonsPlace(
        barHeight: barHeight, left: left, diameter: diameter, spacing: spacing)
      self?.placeWindowButtons()
      result(nil)
    }
    for name in [
      NSWindow.didResizeNotification,
      NSWindow.didEndLiveResizeNotification,
      NSWindow.didExitFullScreenNotification,
      NSWindow.didBecomeKeyNotification,
    ] {
      NotificationCenter.default.addObserver(
        self, selector: #selector(windowButtonsMoved), name: name, object: self)
    }
  }

  @objc private func windowButtonsMoved(_ notification: Notification) {
    placeWindowButtons()
  }

  private func placeWindowButtons() {
    guard let place = windowButtonsPlace, !styleMask.contains(.fullScreen),
      let close = standardWindowButton(.closeButton),
      let minimize = standardWindowButton(.miniaturizeButton),
      let zoom = standardWindowButton(.zoomButton),
      let titleBar = close.superview?.superview
    else { return }
    var barFrame = titleBar.frame
    barFrame.size.height = place.barHeight
    barFrame.origin.y = frame.height - place.barHeight
    titleBar.frame = barFrame
    for (index, button) in [close, minimize, zoom].enumerated() {
      let centre = place.left + place.diameter / 2 + CGFloat(index) * place.spacing
      button.setFrameOrigin(
        NSPoint(
          x: centre - button.frame.width / 2,
          y: (place.barHeight - button.frame.height) / 2))
    }
  }
}
