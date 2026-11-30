import 'dart:async';

/// Sends the latest text of the field being edited to the core, one call at a time.
///
/// Text submitted while a call is out waits, and only the newest of the waiting texts is sent
/// next, so a burst of keystrokes costs a few calls and no keystroke is lost: every text holds
/// all the ones before it.
final class FieldTextSender {
  /// A sender that calls [send] with each text. [send] handles its own failures.
  FieldTextSender(this._send);

  final Future<void> Function(String text) _send;
  String? _pending;
  bool _sending = false;
  final List<Completer<void>> _waiters = [];

  /// Whether text is waiting or a call is out.
  bool get busy => _pending != null || _sending;

  /// Asks for [text] to be sent as soon as no call is out.
  void submit(String text) {
    _pending = text;
    _start();
  }

  /// Forgets the text that is waiting.
  void discard() => _pending = null;

  /// Completes when everything submitted so far has been sent.
  Future<void> flush() async {
    _start();
    if (!_sending) return;
    final waiter = Completer<void>();
    _waiters.add(waiter);
    await waiter.future;
  }

  void _start() {
    if (_sending || _pending == null) return;
    _sending = true;
    unawaited(_drain());
  }

  Future<void> _drain() async {
    try {
      String? text;
      while ((text = _pending) != null) {
        _pending = null;
        await _send(text!);
      }
    } finally {
      _sending = false;
      for (final waiter in _waiters) {
        waiter.complete();
      }
      _waiters.clear();
    }
  }
}
