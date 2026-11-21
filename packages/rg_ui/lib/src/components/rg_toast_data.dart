import 'package:flutter/foundation.dart';

import '../icons/rg_icons.dart';
import '../tokens/colors.g.dart';

/// The meaning of a toast, which sets its icon.
enum RgToastKind {
  /// Something finished: a check in the success tone.
  success(RgIcons.check, RgIconTone.success),

  /// Something is in progress: a progress glyph in the accent tone. It stays
  /// until it is dismissed or replaced by the result.
  working(RgIcons.refresh, RgIconTone.accent),

  /// A neutral notice about what the app did on its own: a zap in the accent
  /// tone.
  info(RgIcons.zap, RgIconTone.accent),

  /// Something failed: an alert in the danger tone, with a danger border.
  error(RgIcons.alert, RgIconTone.danger);

  const RgToastKind(this.icon, this.tone);

  /// The glyph in front of the message.
  final RgIcons icon;

  /// The tone of [icon].
  final RgIconTone tone;
}

/// What a toast says and offers.
///
/// A toast with an [actionLabel] stays until the user acts on it or dismisses
/// it in code; any other toast goes away after [RgToaster.autoDismissAfter].
@immutable
class RgToastData {
  /// Creates a toast showing [message].
  const RgToastData({
    required this.message,
    this.kind = RgToastKind.success,
    this.actionLabel,
    this.onAction,
  }) : assert(
         (actionLabel == null) == (onAction == null),
         'actionLabel and onAction go together',
       );

  /// The text of the toast.
  final String message;

  /// The meaning of the toast.
  final RgToastKind kind;

  /// The label of the action button, such as "Undo".
  final String? actionLabel;

  /// Called when the action button is pressed; the toast then disappears.
  final VoidCallback? onAction;

  /// Whether the toast stays until the user or the code dismisses it.
  bool get persistent => actionLabel != null || kind == RgToastKind.working;
}
