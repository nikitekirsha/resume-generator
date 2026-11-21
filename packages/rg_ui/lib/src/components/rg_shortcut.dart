import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

import '../tokens/spacing.dart';
import 'rg_kbd.dart';
import 'rg_key_combo.dart';

/// A row of key chips for a keyboard shortcut, one chip per key.
///
/// The chips follow [platform] (the running platform by default); see
/// [RgKeyCombo.faces] for the mapping.
class RgShortcut extends StatelessWidget {
  /// Shows [combo] for [platform], or for [defaultTargetPlatform] when null.
  const RgShortcut(
    this.combo, {
    this.platform,
    this.spacing = RgSpacing.x1,
    super.key,
  });

  /// The shortcut to show.
  final RgKeyCombo combo;

  /// The platform whose key names are used.
  final TargetPlatform? platform;

  /// Space between chips.
  final double spacing;

  @override
  Widget build(BuildContext context) {
    final faces = combo.faces(platform ?? defaultTargetPlatform);
    return Semantics(
      label: faces.map((face) => face.description).join('+'),
      excludeSemantics: true,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: spacing,
        children: [
          for (final face in faces)
            face.text != null ? RgKbd.text(face.text!) : RgKbd.icon(face.icon!),
        ],
      ),
    );
  }
}
