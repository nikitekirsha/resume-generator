/// Icons of the interface, one per file in `assets/icons`.
///
/// Icons are 16 px, except key and mini icons which are 12 px.
enum RgIcons {
  /// The icon `alert`.
  alert('alert'),

  /// The icon `arrowRight`.
  arrowRight('arrowRight'),

  /// The icon `back`.
  back('back'),

  /// The icon `briefcase`.
  briefcase('briefcase'),

  /// The icon `bullets`.
  bullets('bullets'),

  /// The icon `calendar`.
  calendar('calendar'),

  /// The icon `check`.
  check('check'),

  /// The icon `chevronDown`.
  chevronDown('chevronDown'),

  /// The icon `chevronRight`.
  chevronRight('chevronRight'),

  /// The icon `chevronUp`.
  chevronUp('chevronUp'),

  /// The icon `clipboard`.
  clipboard('clipboard'),

  /// The icon `close`.
  close('close'),

  /// The icon `command`.
  command('command'),

  /// The icon `copy`.
  copy('copy'),

  /// The icon `doc`.
  doc('doc'),

  /// The icon `dot`.
  dot('dot'),

  /// The icon `download`.
  download('download'),

  /// The icon `drag`.
  drag('drag'),

  /// The icon `external`.
  external('external'),

  /// The icon `eye`.
  eye('eye'),

  /// The icon `eyeOff`.
  eyeOff('eyeOff'),

  /// The icon `fit`.
  fit('fit'),

  /// The icon `folder`.
  folder('folder'),

  /// The icon `gear`.
  gear('gear'),

  /// The icon `globe`.
  globe('globe'),

  /// The icon `grip`.
  grip('grip'),

  /// The icon `help`.
  help('help'),

  /// The icon `history`.
  history('history'),

  /// The icon `image`.
  image('image'),

  /// The icon `key/arrowDown`.
  keyArrowDown('key_arrowDown'),

  /// The icon `key/arrowUp`.
  keyArrowUp('key_arrowUp'),

  /// The icon `key/backspace`.
  keyBackspace('key_backspace'),

  /// The icon `key/command`.
  keyCommand('key_command'),

  /// The icon `key/control`.
  keyControl('key_control'),

  /// The icon `key/option`.
  keyOption('key_option'),

  /// The icon `key/return`.
  keyReturn('key_return'),

  /// The icon `key/shift`.
  keyShift('key_shift'),

  /// The icon `key/win`.
  keyWin('key_win'),

  /// The icon `link`.
  link('link'),

  /// The icon `link2`.
  link2('link2'),

  /// The icon `lock`.
  lock('lock'),

  /// The icon `lockOpen`.
  lockOpen('lockOpen'),

  /// The icon `mail`.
  mail('mail'),

  /// The icon `mini/chevronDown`.
  miniChevronDown('mini_chevronDown'),

  /// The icon `minus`.
  minus('minus'),

  /// The icon `minusCircle`.
  minusCircle('minusCircle'),

  /// The icon `more`.
  more('more'),

  /// The icon `panelLeft`.
  panelLeft('panelLeft'),

  /// The icon `panelRight`.
  panelRight('panelRight'),

  /// The icon `pencil`.
  pencil('pencil'),

  /// The icon `phone`.
  phone('phone'),

  /// The icon `plug`.
  plug('plug'),

  /// The icon `plus`.
  plus('plus'),

  /// The icon `plusCircle`.
  plusCircle('plusCircle'),

  /// The icon `redo`.
  redo('redo'),

  /// The icon `refresh`.
  refresh('refresh'),

  /// The icon `rows`.
  rows('rows'),

  /// The icon `search`.
  search('search'),

  /// The icon `sliders`.
  sliders('sliders'),

  /// The icon `tag`.
  tag('tag'),

  /// The icon `target`.
  target('target'),

  /// The icon `terminal`.
  terminal('terminal'),

  /// The icon `trash`.
  trash('trash'),

  /// The icon `type`.
  type('type'),

  /// The icon `undo`.
  undo('undo'),

  /// The icon `upload`.
  upload('upload'),

  /// The icon `user`.
  user('user'),

  /// The icon `zap`.
  zap('zap');

  const RgIcons(this._name);

  final String _name;

  /// Path of the SVG asset inside this package.
  String get assetPath => 'assets/icons/$_name.svg';

  /// Width and height of the icon at its design size.
  double get designSize =>
      _name.startsWith('key_') || _name.startsWith('mini_') ? 12 : 16;
}
