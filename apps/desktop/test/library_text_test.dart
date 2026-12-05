import 'package:flutter_test/flutter_test.dart';
import 'package:resume_generator/features/import/model/recognition_text.dart';
import 'package:resume_generator/features/import/model/review_text.dart';
import 'package:resume_generator/features/library/model/resume_meta.dart';
import 'package:resume_generator/src/bridge/api/import.dart';
import 'package:resume_generator/src/bridge/api/library.dart';

import 'support/fake_library.dart';

void main() {
  final now = DateTime(2026, 11, 30, 12);

  group('the line under a card', () {
    test('counts the versions and says when the resume was edited', () {
      final today = fakeResume(
        'a',
        'Data engineer',
        versions: 3,
        modifiedUnixMs: DateTime(2026, 11, 30, 9).millisecondsSinceEpoch,
      );
      expect(resumeMeta(today, now), '3 versions · Edited today');
      final older = fakeResume(
        'b',
        'Product designer',
        versions: 2,
        modifiedUnixMs: DateTime(2026, 11, 12).millisecondsSinceEpoch,
      );
      expect(resumeMeta(older, now), '2 versions · 12 Nov');
    });

    test('says yesterday, and the year of an older year', () {
      final yesterday = fakeResume(
        'a',
        'A',
        modifiedUnixMs: DateTime(2026, 11, 29, 23).millisecondsSinceEpoch,
      );
      expect(resumeMeta(yesterday, now), '1 version · Edited yesterday');
      final lastYear = fakeResume(
        'b',
        'B',
        modifiedUnixMs: DateTime(2025, 3, 4).millisecondsSinceEpoch,
      );
      expect(resumeMeta(lastYear, now), '1 version · 4 Mar 2025');
    });

    test('names the source of a pending import and asks for a review', () {
      const pending = LibraryEntry(
        id: 'd',
        name: 'Untitled import',
        file: '',
        damaged: false,
        modifiedUnixMs: 1,
        versions: [],
        archived: false,
        source: ImportSourceKindView.pdf,
        pendingImport: true,
      );
      expect(resumeMeta(pending, now), 'Imported from PDF · needs review');
    });

    test('says a damaged file cannot be opened', () {
      const damaged = LibraryEntry(
        name: 'broken.json',
        file: 'broken.json',
        damaged: true,
        modifiedUnixMs: 0,
        versions: [],
        archived: false,
        pendingImport: false,
      );
      expect(resumeMeta(damaged, now), "Can't be opened");
    });

    test('lists the version names for the tooltip', () {
      final resume = fakeResume('a', 'A', versions: 3);
      expect(versionNames(resume), 'Main, Version 1, Version 2');
    });
  });

  group('the paste box counter', () {
    test('reads as the cards say it', () {
      expect(
        recognitionText(const RecognitionView(words: 70, sections: 2, jobs: 2)),
        '70 words · 2 sections and 2 jobs recognized so far',
      );
    });

    test('is honest about text that is not recognized and about no text', () {
      expect(
        recognitionText(const RecognitionView(words: 1, sections: 0, jobs: 0)),
        '1 word · nothing recognized yet',
      );
      expect(
        recognitionText(const RecognitionView(words: 0, sections: 0, jobs: 0)),
        'Paste or type the text of your resume',
      );
      expect(
        recognitionText(const RecognitionView(words: 9, sections: 1, jobs: 0)),
        '9 words · 1 section recognized so far',
      );
    });
  });

  group('the review', () {
    test('cuts a group tag after four skills', () {
      const group = SkillGroupingView(
        label: 'Data',
        skills: ['Spark', 'Flink', 'Kafka', 'dbt', 'Airflow'],
      );
      expect(groupTag(group), 'Data: Spark, Flink, Kafka, dbt, ...');
    });

    test('says how many unmatched lines are kept', () {
      expect(notesText(2), '2 unmatched lines will be kept as notes.');
      expect(notesText(1), '1 unmatched line will be kept as a note.');
    });

    test('describes the original above its text', () {
      expect(sourceHint(fakePending()), 'Page 1 of 1 · text layer found');
      expect(
        sourceHint(fakePending(source: ImportSourceKindView.text)),
        'Text',
      );
    });
  });
}
