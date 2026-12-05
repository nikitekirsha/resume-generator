import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/language_names.dart';
import 'package:resume_generator/features/languages/controller/untranslated_review.dart';
import 'package:resume_generator/src/bridge/api/inspector.dart';
import 'package:rg_ui/rg_ui.dart';

/// The warning above the page in a language that lacks some texts: how many, the first ones by
/// name, and "Review", which walks through them on the page ("Next" once it has started).
class UntranslatedBanner extends ConsumerStatefulWidget {
  /// Shows what [missing] says for the document at [revision] in the version [versionKey],
  /// [width] logical pixels wide like the page below it.
  const UntranslatedBanner({
    required this.missing,
    required this.revision,
    required this.versionKey,
    required this.width,
    super.key,
  });

  /// The texts the open language lacks.
  final UntranslatedView missing;

  /// The document revision, to read the texts again after a change.
  final int revision;

  /// Names the open version, so switching it reads the texts again.
  final String versionKey;

  /// The width of the page.
  final double width;

  /// Height of the banner.
  static const double height = RgBanner.height;

  /// How many texts the message names.
  static const int namedTexts = 3;

  /// The longest a named text is, in characters.
  static const int nameLength = 28;

  @override
  ConsumerState<UntranslatedBanner> createState() => _UntranslatedBannerState();
}

class _UntranslatedBannerState extends ConsumerState<UntranslatedBanner> {
  @override
  void didUpdateWidget(UntranslatedBanner oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.missing.language != widget.missing.language ||
        oldWidget.versionKey != widget.versionKey) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) ref.read(untranslatedReviewProvider.notifier).reset();
      });
    }
  }

  static String _short(String text) {
    final line = text.replaceAll(RegExp(r'\s+'), ' ').trim();
    return line.length <= UntranslatedBanner.nameLength
        ? line
        : '${line.substring(0, UntranslatedBanner.nameLength - 1).trimRight()}...';
  }

  @override
  Widget build(BuildContext context) {
    final missing = widget.missing;
    final count = missing.count;
    final texts = ref
        .watch(
          untranslatedTextsProvider((
            revision: widget.revision,
            key: '${missing.language} ${widget.versionKey} $count',
          )),
        )
        .value;
    final language = LanguageNames.of(missing.language);
    final named = [
      for (final text in (texts ?? const []).take(
        UntranslatedBanner.namedTexts,
      ))
        if (text.text.trim().isNotEmpty) '"${_short(text.text)}"',
    ];
    final more = count > named.length && named.isNotEmpty ? ', ...' : '';
    final list = named.isEmpty ? '' : ': ${named.join(', ')}$more';
    final reviewing = ref.watch(untranslatedReviewProvider) != null;
    return SizedBox(
      width: widget.width,
      child: RgBanner(
        kind: RgBannerKind.warning,
        message: trn(
          count,
          '{count} text is not translated to {language}{list}',
          '{count} texts are not translated to {language}{list}',
          {'language': language, 'list': list},
        ),
        actionLabel: reviewing ? tr('Next') : tr('Review'),
        onAction: () => ref.read(untranslatedReviewProvider.notifier).next(),
      ),
    );
  }
}
