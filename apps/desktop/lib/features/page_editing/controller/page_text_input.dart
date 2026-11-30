import 'package:flutter/services.dart';

/// What the text input client reports to, and reads from, the page editor.
abstract interface class PageTextInputHost {
  /// The text, selection and composing range of the field being edited.
  TextEditingValue get editingValue;

  /// The platform changed the text, the selection or the composing range: typing, an input
  /// method composing or committing, a selection move it handled itself.
  void inputChanged(List<TextEditingDelta> deltas);

  /// The platform sent the whole value, as platforms without deltas do.
  void inputReplaced(TextEditingValue value);

  /// The platform asks for the action of the Return key.
  void inputAction(TextInputAction action);

  /// The platform closed the connection (the window lost focus, the input method went away).
  void inputClosed();
}

/// The connection between the platform's text input (keyboard, input methods) and the field
/// being edited on the page.
///
/// It takes the deltas the engine sends so the editor can tell typing from composing (a platform
/// that sends whole values is served too), and keeps no text of its own: the host owns the
/// value.
final class PageTextInput with TextInputClient, DeltaTextInputClient {
  /// A client that reports to [host].
  PageTextInput(this.host);

  /// Where changes go.
  final PageTextInputHost host;

  @override
  TextEditingValue? get currentTextEditingValue => host.editingValue;

  @override
  AutofillScope? get currentAutofillScope => null;

  @override
  void updateEditingValueWithDeltas(List<TextEditingDelta> textEditingDeltas) =>
      host.inputChanged(textEditingDeltas);

  @override
  void updateEditingValue(TextEditingValue value) => host.inputReplaced(value);

  @override
  void performAction(TextInputAction action) => host.inputAction(action);

  @override
  void connectionClosed() => host.inputClosed();

  @override
  void performPrivateCommand(String action, Map<String, dynamic> data) {}

  @override
  void updateFloatingCursor(RawFloatingCursorPoint point) {}

  @override
  void showAutocorrectionPromptRect(int start, int end) {}
}
