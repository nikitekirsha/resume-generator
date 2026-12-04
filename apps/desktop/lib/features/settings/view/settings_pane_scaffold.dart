import 'package:flutter/widgets.dart';
import 'package:rg_ui/rg_ui.dart';

/// The frame every pane shares: a scrolling column with the pane's title (and an optional line
/// under it) and its cards (design: `Content`).
class SettingsPaneScaffold extends StatelessWidget {
  /// A pane titled [title] holding [children].
  const SettingsPaneScaffold({
    required this.title,
    required this.children,
    this.hint,
    this.action,
    this.padding = defaultPadding,
    this.gap = 20,
    super.key,
  });

  /// The padding of panes without a hint: 28 above, 36 at the sides.
  static const EdgeInsets defaultPadding = EdgeInsets.fromLTRB(36, 28, 36, 28);

  /// The padding of panes with a hint under the title.
  static const EdgeInsets hintedPadding = EdgeInsets.fromLTRB(32, 28, 32, 28);

  /// The pane's title.
  final String title;

  /// A line of explanation under the title.
  final String? hint;

  /// A control at the right of the title, such as "Reset all".
  final Widget? action;

  /// The space around the pane.
  final EdgeInsets padding;

  /// The space between the title and the cards.
  final double gap;

  /// The cards.
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return SingleChildScrollView(
      padding: padding,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: gap,
        children: [
          Row(
            spacing: RgSpacing.x3,
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: RgSpacing.x1,
                  children: [
                    Semantics(
                      header: true,
                      child: Text(
                        title,
                        style: RgTextStyles.heading.copyWith(
                          color: RgColors.textPrimary,
                        ),
                      ),
                    ),
                    if (hint != null)
                      Text(
                        hint!,
                        style: RgTextStyles.body.copyWith(
                          color: RgColors.textSecondary,
                        ),
                      ),
                  ],
                ),
              ),
              ?action,
            ],
          ),
          ...children,
        ],
      ),
    );
  }
}
