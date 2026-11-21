import 'package:flutter/foundation.dart';

/// Opens and closes an [RgPopover].
///
/// Create one, pass it to the popover and call [show], [hide] or [toggle],
/// for example from the anchor's `onPressed`. Listeners are told when
/// [isOpen] changes, so the anchor can reflect it (a pressed look, a chevron).
class RgPopoverController extends ChangeNotifier {
  bool _isOpen = false;

  /// Whether the popover is open.
  bool get isOpen => _isOpen;

  /// Opens the popover.
  void show() => _set(true);

  /// Closes the popover.
  void hide() => _set(false);

  /// Opens the popover when closed and closes it when open.
  void toggle() => _set(!_isOpen);

  void _set(bool value) {
    if (_isOpen == value) return;
    _isOpen = value;
    notifyListeners();
  }
}
