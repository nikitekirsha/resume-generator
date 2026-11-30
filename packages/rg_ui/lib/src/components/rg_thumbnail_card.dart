import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';

import '../tokens/colors.g.dart';
import '../tokens/radii.dart';
import '../tokens/spacing.dart';
import '../tokens/text_styles.dart';

/// A card of a grid: a picture of the thing, its title and a line of meta text.
///
/// The picture is [thumbnail], drawn as given (the design's white page is 220 by 286). Pressing
/// the card calls [onPressed] (select); [onActivate] runs on a double click and [onSecondaryTap]
/// on a right click. A [selected] card sits on `bg/selected` inside a `border/focus` outline.
///
/// The card takes no keyboard focus of its own. The grid around it is one focus stop, like a
/// list box: it moves the selection with the arrow keys and activates the selected card with
/// Return. The card tells assistive technology that it is a selectable button.
class RgThumbnailCard extends StatefulWidget {
  /// A card showing [thumbnail] over [title] and [meta].
  const RgThumbnailCard({
    required this.thumbnail,
    required this.thumbnailWidth,
    required this.title,
    required this.meta,
    required this.onPressed,
    this.onActivate,
    this.onSecondaryTap,
    this.selected = false,
    this.semanticLabel,
    super.key,
  });

  /// Padding between the card's edge and its content.
  static const double padding = 6;

  /// Width of the outline of a selected card.
  static const double selectedBorderWidth = 1.5;

  /// The picture.
  final Widget thumbnail;

  /// The width of [thumbnail]; the title and the meta line are cut to it.
  final double thumbnailWidth;

  /// The title under the picture.
  final String title;

  /// The line under the title; give it the text color it needs (a warning, for example).
  final Widget meta;

  /// Called on a click or a tap; selects the card.
  final VoidCallback? onPressed;

  /// Called on a double click; opens the card.
  final VoidCallback? onActivate;

  /// Called on a right click; shows the card's menu.
  final VoidCallback? onSecondaryTap;

  /// Whether the card is the selected one.
  final bool selected;

  /// What assistive technology reads; the title when null.
  final String? semanticLabel;

  @override
  State<RgThumbnailCard> createState() => _RgThumbnailCardState();
}

class _RgThumbnailCardState extends State<RgThumbnailCard> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final selected = widget.selected;
    final background = selected
        ? RgColors.bgSelected
        : (_hovered ? RgColors.bgHover : null);
    return Semantics(
      container: true,
      button: true,
      selected: selected,
      label: widget.semanticLabel ?? widget.title,
      onTap: widget.onPressed,
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        onEnter: (_) => setState(() => _hovered = true),
        onExit: (_) => setState(() => _hovered = false),
        // Selecting on the pointer down keeps a click from waiting for a double click.
        child: Listener(
          behavior: HitTestBehavior.opaque,
          onPointerDown: (event) {
            if (event.buttons & kPrimaryButton != 0) widget.onPressed?.call();
          },
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            excludeFromSemantics: true,
            onDoubleTap: widget.onActivate,
            onSecondaryTap: widget.onSecondaryTap,
            child: Container(
              padding: const EdgeInsets.all(RgThumbnailCard.padding),
              // The outline is always there, transparent while unselected, so selecting a card
              // does not move the grid.
              decoration: BoxDecoration(
                color: background,
                borderRadius: RgRadii.popover,
                border: Border.all(
                  color: selected
                      ? RgColors.borderFocus
                      : const Color(0x00000000),
                  width: RgThumbnailCard.selectedBorderWidth,
                ),
              ),
              child: SizedBox(
                width: widget.thumbnailWidth,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: RgSpacing.x2 + 2,
                  children: [
                    widget.thumbnail,
                    Padding(
                      padding: const EdgeInsets.fromLTRB(
                        RgSpacing.x1,
                        0,
                        RgSpacing.x1,
                        RgSpacing.x1,
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        spacing: 2,
                        children: [
                          Text(
                            widget.title,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: RgTextStyles.bodyStrong.copyWith(
                              color: RgColors.textPrimary,
                            ),
                          ),
                          widget.meta,
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
