import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/page_controls/model/date_text.dart';
import 'package:resume_generator/features/page_controls/model/page_blocks.dart';
import 'package:resume_generator/features/page_controls/model/region_names.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:rg_ui/rg_ui.dart';

PageBlock _block(
  String node,
  PageBlockKind kind,
  Rect rect, {
  String section = 's1',
  int page = 0,
}) =>
    PageBlock(node: node, kind: kind, section: section, page: page, rect: rect);

void main() {
  final blocks = PageBlocks(
    [
      _block(
        's1',
        PageBlockKind.section,
        const Rect.fromLTRB(50, 100, 550, 400),
      ),
      _block('e1', PageBlockKind.entry, const Rect.fromLTRB(50, 130, 550, 250)),
      _block(
        'b1',
        PageBlockKind.bullet,
        const Rect.fromLTRB(50, 160, 550, 180),
      ),
      _block(
        'b2',
        PageBlockKind.bullet,
        const Rect.fromLTRB(50, 185, 550, 205),
      ),
      _block('e2', PageBlockKind.entry, const Rect.fromLTRB(50, 260, 550, 380)),
      _block(
        'b3',
        PageBlockKind.bullet,
        const Rect.fromLTRB(50, 290, 550, 310),
      ),
      _block(
        's2',
        PageBlockKind.section,
        const Rect.fromLTRB(50, 420, 550, 500),
        section: 's2',
      ),
    ],
    const [(50, 550)],
  );

  group('what is under a point', () {
    test(
      'the innermost block wins: a bullet over its entry over its section',
      () {
        expect(blocks.at(0, const Offset(300, 170))?.node, 'b1');
        expect(blocks.at(0, const Offset(300, 140))?.node, 'e1');
        expect(blocks.at(0, const Offset(300, 110))?.node, 's1');
        expect(blocks.at(0, const Offset(300, 450))?.node, 's2');
      },
    );

    test(
      'the room of the handle left of the column counts, further left does not',
      () {
        expect(
          blocks
              .at(0, const Offset(50 - PageBlocks.handleReach + 1, 170))
              ?.node,
          'b1',
        );
        expect(
          blocks.at(0, const Offset(50 - PageBlocks.handleReach - 1, 170)),
          isNull,
        );
      },
    );

    test('nothing is found between blocks or on another page', () {
      expect(blocks.at(0, const Offset(300, 410)), isNull);
      expect(blocks.at(1, const Offset(300, 170)), isNull);
    });
  });

  group('what the toolbar acts on', () {
    test(
      'a bullet hands over to its entry, an entry and a section to themselves',
      () {
        expect(blocks.targetOf(blocks.of('b2')!)?.node, 'e1');
        expect(blocks.targetOf(blocks.of('e2')!)?.node, 'e2');
        expect(blocks.targetOf(blocks.of('s2')!)?.node, 's2');
      },
    );

    test('the contact line has no toolbar', () {
      final contacts = _block(
        'contacts',
        PageBlockKind.contacts,
        const Rect.fromLTRB(50, 40, 550, 60),
        section: 'contacts',
      );
      expect(PageBlocks([contacts], const []).targetOf(contacts), isNull);
    });
  });

  group('lists', () {
    test('siblings are the blocks of the same list in reading order', () {
      expect(
        [for (final b in blocks.siblings(blocks.of('b1')!)) b.node],
        ['b1', 'b2'],
      );
      expect(
        [for (final b in blocks.siblings(blocks.of('e1')!)) b.node],
        ['e1', 'e2'],
      );
      expect(
        [for (final b in blocks.siblings(blocks.of('s1')!)) b.node],
        ['s1', 's2'],
      );
    });

    test('a block that continues on the next page is one sibling', () {
      final split = PageBlocks(
        [
          _block(
            'e1',
            PageBlockKind.entry,
            const Rect.fromLTRB(50, 700, 550, 790),
          ),
          _block(
            'e1',
            PageBlockKind.entry,
            const Rect.fromLTRB(50, 40, 550, 80),
            page: 1,
          ),
          _block(
            'e2',
            PageBlockKind.entry,
            const Rect.fromLTRB(50, 100, 550, 200),
            page: 1,
          ),
        ],
        const [(50, 550), (50, 550)],
      );
      expect(
        [for (final b in split.siblings(split.of('e1')!)) b.node],
        ['e1', 'e2'],
      );
      expect(split.allOf('e1'), hasLength(2));
    });
  });

  group('dates as typed', () {
    test('a date reads as month and year, or the year alone', () {
      expect(
        DateText.of(const PartialDateView(year: 2021, month: 3)),
        'Mar 2021',
      );
      expect(DateText.of(const PartialDateView(year: 2021)), '2021');
    });

    test('the end reads Present, the stored date, or what was typed', () {
      expect(
        DateText.end(const EntryDatesView(endKind: DateEndView.present)),
        'Present',
      );
      expect(DateText.end(const EntryDatesView(endKind: DateEndView.none)), '');
      expect(
        DateText.end(
          const EntryDatesView(
            endKind: DateEndView.none,
            endDraft: DateDraftView(text: 'mar 2x', reason: 'no'),
          ),
        ),
        'mar 2x',
      );
    });

    test('a picked value is typed the way the core parses it', () {
      expect(
        DateText.typed(const RgDateValue(year: 2021, month: 3)),
        'Mar 2021',
      );
      expect(DateText.typed(const RgDateValue(year: 2021)), '2021');
      expect(DateText.typed(const RgDateValue.ongoing()), 'now');
      expect(DateText.typed(null), '');
    });
  });

  test('a region is named when known and shown by its code otherwise', () {
    expect(RegionNames.of('DE'), 'Germany');
    expect(RegionNames.of('de'), 'Germany');
    expect(RegionNames.of('ZZ'), 'ZZ');
  });
}
