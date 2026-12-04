import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/agents/controller/proposal_review_controller.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:rg_ui/rg_ui.dart';

import 'change_popover.dart';

/// What the review paints over one page: a tinted block with a bar at its left edge for each
/// undecided change (green for an addition or an edit, red for a removal) and the popover of the
/// current change. It is the `overlay` of an `RgPageView` while a proposal is under review, in
/// place of the editing surface, so nothing on the page can be edited.
class ProposalOverlay extends ConsumerWidget {
  /// The overlay of page [page] drawn at [scale] logical pixels per point.
  const ProposalOverlay({
    required this.review,
    required this.page,
    required this.scale,
    super.key,
  });

  /// The proposal under review.
  final ProposalReview review;

  /// Zero-based page index.
  final int page;

  /// Logical pixels per point.
  final double scale;

  /// Opacity of a tint over the page (design: `Added`, `Removed`).
  static const double addedTint = 0.12;
  static const double removedTint = 0.13;

  /// Width of the bar beside a block and the space between the bar and the block.
  static const double barWidth = 3;
  static const double barGap = 3;

  /// Radius of a tint.
  static const double tintRadius = 3;

  /// How far the popover sits above the top of its block, and beyond the block's right edge.
  static const double popoverRise = 37;
  static const double popoverOverhang = 19;

  /// The space between the popover and the page's edge when it has no block to sit at.
  static const double popoverMargin = 24;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final controller = ref.read(proposalReviewProvider.notifier);
    final marks = review.page.marks;
    final current = review.currentChange;
    final anchor = _anchor(review.currentMark);
    return Stack(
      clipBehavior: Clip.none,
      children: [
        for (final mark in marks)
          if (_isPending(mark.index))
            for (final rect in mark.rects)
              if (rect.page == page)
                _Mark(rect: rect, mark: mark.mark, scale: scale),
        if (current != null &&
            review.popoverOpen &&
            (anchor?.page ?? 0) == page)
          Positioned.fill(
            child: CustomSingleChildLayout(
              delegate: _PopoverLayout(
                anchor: anchor == null
                    ? null
                    : Rect.fromLTWH(
                        anchor.x * scale,
                        anchor.y * scale,
                        anchor.width * scale,
                        anchor.height * scale,
                      ),
              ),
              child: CallbackShortcuts(
                bindings: {
                  const SingleActivator(LogicalKeyboardKey.escape):
                      controller.closePopover,
                },
                child: Focus(
                  autofocus: true,
                  child: ChangePopover(
                    change: current,
                    onReject: () => controller.reject(current.index),
                    onAccept: () => controller.accept(current.index),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }

  bool _isPending(int index) => review.proposal.changes.any(
    (change) =>
        change.index == index &&
        change.decision == ProposalDecisionView.pending,
  );

  static ProposalRectView? _anchor(ProposalMarkedChangeView? mark) =>
      mark?.rects.firstOrNull;
}

class _Mark extends StatelessWidget {
  const _Mark({required this.rect, required this.mark, required this.scale});

  final ProposalRectView rect;
  final ProposalMarkView mark;
  final double scale;

  @override
  Widget build(BuildContext context) {
    final removed = mark == ProposalMarkView.removed;
    final bar = removed ? RgColors.statusDanger : RgColors.statusSuccess;
    final tint = bar.withValues(
      alpha: removed ? ProposalOverlay.removedTint : ProposalOverlay.addedTint,
    );
    final left = rect.x * scale;
    final top = rect.y * scale;
    final width = rect.width * scale;
    final height = rect.height * scale;
    return Positioned(
      left: left - ProposalOverlay.barWidth - ProposalOverlay.barGap,
      top: top,
      width: width + ProposalOverlay.barWidth + ProposalOverlay.barGap,
      height: height,
      child: IgnorePointer(
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SizedBox(
              width: ProposalOverlay.barWidth,
              child: ColoredBox(color: bar),
            ),
            const SizedBox(width: ProposalOverlay.barGap),
            Expanded(
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: tint,
                  borderRadius: BorderRadius.circular(
                    ProposalOverlay.tintRadius,
                  ),
                ),
                child: const SizedBox.expand(),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Puts the popover by its block, inside the page: its right edge a little past the block's,
/// its top above the block's top, as the design has it.
class _PopoverLayout extends SingleChildLayoutDelegate {
  const _PopoverLayout({required this.anchor});

  /// The block in page coordinates; `null` puts the popover at the top right of the page.
  final Rect? anchor;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      constraints.loosen();

  @override
  Offset getPositionForChild(Size size, Size childSize) {
    final block = anchor;
    final left = block == null
        ? size.width - childSize.width - ProposalOverlay.popoverMargin
        : block.right - childSize.width + ProposalOverlay.popoverOverhang;
    final top = block == null
        ? ProposalOverlay.popoverMargin
        : block.top - ProposalOverlay.popoverRise;
    return Offset(
      math.min(math.max(left, 0), math.max(size.width - childSize.width, 0)),
      math.min(math.max(top, 0), math.max(size.height - childSize.height, 0)),
    );
  }

  @override
  bool shouldRelayout(_PopoverLayout oldDelegate) =>
      oldDelegate.anchor != anchor;
}
