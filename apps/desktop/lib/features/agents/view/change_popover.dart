import 'package:flutter/widgets.dart';
import 'package:resume_generator/src/bridge/api/agents.dart';
import 'package:rg_ui/rg_ui.dart';

/// The card next to the change under review: the agent's title for it, its reason and the
/// buttons to reject or accept that one change. A change the
/// document has moved away from says why and cannot be accepted.
class ChangePopover extends StatelessWidget {
  /// The popover for [change].
  const ChangePopover({
    required this.change,
    required this.onReject,
    required this.onAccept,
    super.key,
  });

  /// Width of the popover.
  static const double width = 300;

  /// The change.
  final ProposalChangeView change;

  /// Called by "Reject".
  final VoidCallback onReject;

  /// Called by "Accept".
  final VoidCallback onAccept;

  @override
  Widget build(BuildContext context) {
    final stale = change.stale;
    return Semantics(
      container: true,
      label: tr('Change: {title}', {'title': change.title}),
      child: Container(
        width: width,
        padding: const EdgeInsets.all(10),
        decoration: BoxDecoration(
          color: RgColors.bgRaised,
          border: Border.all(color: RgColors.borderDefault),
          borderRadius: RgRadii.popover,
          boxShadow: RgShadows.popover,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: RgSpacing.x2,
          children: [
            Text(
              change.title,
              style: RgTextStyles.bodyStrong.copyWith(
                color: RgColors.textPrimary,
              ),
            ),
            if (change.reason.isNotEmpty)
              Text(
                change.reason,
                style: RgTextStyles.smallParagraph.copyWith(
                  color: RgColors.textSecondary,
                ),
              ),
            if (stale != null)
              Text(
                stale,
                style: RgTextStyles.smallParagraph.copyWith(
                  color: RgColors.statusWarning,
                ),
              ),
            Row(
              mainAxisAlignment: MainAxisAlignment.end,
              spacing: 6,
              children: [
                RgButton(label: tr('Reject'), onPressed: onReject),
                RgButton(
                  label: tr('Accept'),
                  kind: RgButtonKind.primary,
                  onPressed: stale == null ? onAccept : null,
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
