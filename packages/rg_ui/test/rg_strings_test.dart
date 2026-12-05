import 'package:flutter_test/flutter_test.dart';
import 'package:rg_ui/rg_ui.dart';

void main() {
  tearDown(RgStrings.useEnglish);

  test('a text without a translation stays English with its placeholders '
      'filled', () {
    expect(tr('Renamed to {name}', {'name': 'Senior'}), 'Renamed to Senior');
    expect(trn(1, '{count} change', '{count} changes'), '1 change');
    expect(trn(4, '{count} change', '{count} changes'), '4 changes');
  });

  test('a catalog translates texts and picks the plural form of its '
      'language', () {
    RgStrings.use('ru', {
      'Cancel': 'Отмена',
      '{count} changes': {
        'one': '{count} изменение',
        'few': '{count} изменения',
        'many': '{count} изменений',
        'other': '{count} изменения',
      },
    });
    expect(tr('Cancel'), 'Отмена');
    expect(tr('Close'), 'Close');
    expect(trn(1, '{count} change', '{count} changes'), '1 изменение');
    expect(trn(3, '{count} change', '{count} changes'), '3 изменения');
    expect(trn(11, '{count} change', '{count} changes'), '11 изменений');
  });

  test('plural categories follow each language', () {
    expect(rgPluralCategory('pl', 22), 'few');
    expect(rgPluralCategory('pl', 21), 'many');
    expect(rgPluralCategory('fr', 0), 'one');
    expect(rgPluralCategory('en', 0), 'other');
    expect(rgPluralCategory('ja', 1), 'other');
  });
}
