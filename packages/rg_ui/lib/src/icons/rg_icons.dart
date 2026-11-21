/// Icons of the design system, one per file in `assets/icons`.
///
/// Icons are 16 px, except key and mini icons which are 12 px.
enum RgIcons {
  /// Design icon `alert`.
  alert('alert'),

  /// Design icon `arrowRight`.
  arrowRight('arrowRight'),

  /// Design icon `back`.
  back('back'),

  /// Design icon `briefcase`.
  briefcase('briefcase'),

  /// Design icon `bullets`.
  bullets('bullets'),

  /// Design icon `calendar`.
  calendar('calendar'),

  /// Design icon `check`.
  check('check'),

  /// Design icon `chevronDown`.
  chevronDown('chevronDown'),

  /// Design icon `chevronRight`.
  chevronRight('chevronRight'),

  /// Design icon `chevronUp`.
  chevronUp('chevronUp'),

  /// Design icon `clipboard`.
  clipboard('clipboard'),

  /// Design icon `close`.
  close('close'),

  /// Design icon `command`.
  command('command'),

  /// Design icon `copy`.
  copy('copy'),

  /// Design icon `doc`.
  doc('doc'),

  /// Design icon `dot`.
  dot('dot'),

  /// Design icon `download`.
  download('download'),

  /// Design icon `drag`.
  drag('drag'),

  /// Design icon `external`.
  external('external'),

  /// Design icon `eye`.
  eye('eye'),

  /// Design icon `eyeOff`.
  eyeOff('eyeOff'),

  /// Design icon `fit`.
  fit('fit'),

  /// Design icon `folder`.
  folder('folder'),

  /// Design icon `gear`.
  gear('gear'),

  /// Design icon `globe`.
  globe('globe'),

  /// Design icon `grip`.
  grip('grip'),

  /// Design icon `help`.
  help('help'),

  /// Design icon `history`.
  history('history'),

  /// Design icon `image`.
  image('image'),

  /// Design icon `key/arrowDown`.
  keyArrowDown('key_arrowDown'),

  /// Design icon `key/arrowUp`.
  keyArrowUp('key_arrowUp'),

  /// Design icon `key/backspace`.
  keyBackspace('key_backspace'),

  /// Design icon `key/command`.
  keyCommand('key_command'),

  /// Design icon `key/control`.
  keyControl('key_control'),

  /// Design icon `key/option`.
  keyOption('key_option'),

  /// Design icon `key/return`.
  keyReturn('key_return'),

  /// Design icon `key/shift`.
  keyShift('key_shift'),

  /// Design icon `key/win`.
  keyWin('key_win'),

  /// Design icon `link`.
  link('link'),

  /// Design icon `link2`.
  link2('link2'),

  /// Design icon `lock`.
  lock('lock'),

  /// Design icon `lockOpen`.
  lockOpen('lockOpen'),

  /// Design icon `mail`.
  mail('mail'),

  /// Design icon `mini/chevronDown`.
  miniChevronDown('mini_chevronDown'),

  /// Design icon `minus`.
  minus('minus'),

  /// Design icon `minusCircle`.
  minusCircle('minusCircle'),

  /// Design icon `more`.
  more('more'),

  /// Design icon `panelLeft`.
  panelLeft('panelLeft'),

  /// Design icon `panelRight`.
  panelRight('panelRight'),

  /// Design icon `pencil`.
  pencil('pencil'),

  /// Design icon `phone`.
  phone('phone'),

  /// Design icon `plug`.
  plug('plug'),

  /// Design icon `plus`.
  plus('plus'),

  /// Design icon `plusCircle`.
  plusCircle('plusCircle'),

  /// Design icon `redo`.
  redo('redo'),

  /// Design icon `refresh`.
  refresh('refresh'),

  /// Design icon `rows`.
  rows('rows'),

  /// Design icon `search`.
  search('search'),

  /// Design icon `sliders`.
  sliders('sliders'),

  /// Design icon `tag`.
  tag('tag'),

  /// Design icon `target`.
  target('target'),

  /// Design icon `terminal`.
  terminal('terminal'),

  /// Design icon `trash`.
  trash('trash'),

  /// Design icon `type`.
  type('type'),

  /// Design icon `undo`.
  undo('undo'),

  /// Design icon `upload`.
  upload('upload'),

  /// Design icon `user`.
  user('user'),

  /// Design icon `zap`.
  zap('zap');

  const RgIcons(this._name);

  final String _name;

  /// Path of the SVG asset inside this package.
  String get assetPath => 'assets/icons/$_name.svg';

  /// Width and height of the icon at its design size.
  double get designSize =>
      _name.startsWith('key_') || _name.startsWith('mini_') ? 12 : 16;
}
