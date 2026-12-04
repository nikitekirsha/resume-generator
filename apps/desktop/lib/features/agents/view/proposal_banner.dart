import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/features/agents/controller/proposal_review_controller.dart';
import 'package:resume_generator/features/agents/model/agent_text.dart';
import 'package:rg_ui/rg_ui.dart';

/// The strip over the canvas while an agent's proposal is under review: who proposed how many
/// changes to which version, "Reject all", "Next change" and "Accept all" (design: `Review bar`).
class ProposalBanner extends ConsumerWidget {
  /// The banner for [review].
  const ProposalBanner({required this.review, super.key});

  /// The proposal under review.
  final ProposalReview review;

  /// Height from the design.
  static const double height = 40;

  static const EdgeInsets _padding = EdgeInsets.only(left: 14, right: 12);

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final controller = ref.read(proposalReviewProvider.notifier);
    return Semantics(
      container: true,
      liveRegion: true,
      child: Container(
        height: height,
        padding: _padding,
        decoration: const BoxDecoration(
          color: RgColors.bgSelected,
          border: Border(bottom: BorderSide(color: RgColors.accentSoftBorder)),
        ),
        child: Row(
          spacing: 10,
          children: [
            const RgIcon(RgIcons.terminal, tone: RgIconTone.accent),
            Expanded(
              child: Text(
                proposalBannerText(review.proposal),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: RgTextStyles.bodyStrong.copyWith(
                  color: RgColors.textPrimary,
                ),
              ),
            ),
            RgButton(
              label: 'Reject all',
              kind: RgButtonKind.ghost,
              onPressed: controller.rejectAll,
            ),
            RgButton(label: 'Next change', onPressed: controller.next),
            RgButton(
              label: 'Accept all',
              icon: RgIcons.check,
              kind: RgButtonKind.primary,
              onPressed: controller.acceptAll,
            ),
          ],
        ),
      ),
    );
  }
}
