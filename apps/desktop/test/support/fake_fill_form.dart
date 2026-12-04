import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_instances.dart';
import 'package:resume_generator/features/fill_form/controller/fill_form_window.dart';
import 'package:resume_generator/src/bridge/api/fill_form.dart';

FormFieldView _field(String label, String value, {String? display}) =>
    FormFieldView(label: label, display: display ?? value, value: value);

List<FormFieldView> _job(
  String title,
  String company,
  String from,
  List<String> bullets,
) => [
  _field('Job title', title),
  _field('Company', company),
  _field('From', from),
  _field(
    'Description',
    bullets.join('\n'),
    display: '${bullets.length} bullets, as plain lines',
  ),
];

/// The fields of the design's frame: Alex Morgan's contact rows, three jobs and a school.
FormFieldsView designFields() => FormFieldsView(
  contact: [
    _field('First name', 'Alex'),
    _field('Last name', 'Morgan'),
    _field('Email', 'alex.morgan@example.com'),
    _field('Phone', '+49 1512 3456789'),
    _field('Country code', '+49'),
    _field('City', 'Berlin'),
  ],
  jobs: [
    _job('Senior Data Engineer', 'Northwind Logistics', '03 / 2021', [
      'Designed the shipment-tracking warehouse.',
      'Moved 40 nightly jobs to dbt.',
      'Led a team of four.',
    ]),
    _job('Data Engineer', 'Clinic Labs', '06 / 2018', [
      'Built a streaming ingest.',
      'Reduced warehouse spend by 28%.',
    ]),
    _job('Junior Data Analyst', 'Brightpath', '09 / 2016', [
      'Automated weekly reporting.',
      'Built dashboards.',
    ]),
  ],
  schools: [
    [
      _field('Degree', 'BSc Computer Science'),
      _field('School', 'Technical University of Berlin'),
      _field('From', '2012'),
      _field('To', '2016'),
    ],
  ],
  text: 'Contact\nFirst name: Alex\nLast name: Morgan',
);

/// A resume read for the Fill a form window, answering from memory.
final class FakeFillForm implements CoreFillForm {
  /// A resume called [title] with [versionList] and the fields [fieldsOf] gives for each.
  FakeFillForm({
    this.title = 'Data engineer',
    this.versionList = const [
      FormVersionView(id: 'version00001', name: 'Senior'),
      FormVersionView(id: 'version00002', name: 'Startup'),
    ],
    this.fieldsOf = _designFieldsOf,
  });

  static FormFieldsView _designFieldsOf(String? version, String? language) =>
      designFields();

  /// The title of the resume.
  String title;

  /// The versions of the resume.
  List<FormVersionView> versionList;

  /// Gives the fields of a version in a language.
  FormFieldsView Function(String? version, String? language) fieldsOf;

  /// Whether the next [reloadIfChanged] reports a change.
  bool changed = false;

  /// Fails the next call with this when set.
  Object? failure;

  /// The version and language of every [fields] call.
  final List<(String?, String?)> fieldReads = [];

  /// How often [reloadIfChanged] was asked.
  int reloadChecks = 0;

  @override
  Future<String> name() async => title;

  @override
  Future<List<FormVersionView>> versions() async => versionList;

  @override
  Future<FormFieldsView> fields({String? version, String? language}) async {
    _throwFailure();
    fieldReads.add((version, language));
    return fieldsOf(version, language);
  }

  @override
  Future<bool> reloadIfChanged() async {
    reloadChecks++;
    _throwFailure();
    final result = changed;
    changed = false;
    return result;
  }

  void _throwFailure() {
    final error = failure;
    if (error != null) throw error;
  }
}

/// The native window of the Fill a form process, as a list of what it was asked.
final class FakeFillFormWindow implements FillFormWindow {
  /// Every value [setAlwaysOnTop] was given, in order.
  final List<bool> alwaysOnTop = [];

  /// How often the window was brought to the front.
  int broughtToFront = 0;

  @override
  Future<void> setAlwaysOnTop(bool value) async => alwaysOnTop.add(value);

  @override
  Future<void> bringToFront() async => broughtToFront++;
}

/// The windows of the machine, in memory.
final class FakeFillFormInstances implements FillFormInstances {
  /// The resumes that have a window.
  final Set<String> open = {};

  /// Whether a window answers a request to come to the front.
  bool answers = true;

  /// The resumes whose window was asked to come to the front.
  final List<String> asked = [];

  /// The resumes a window of this process claimed.
  final List<String> claimed = [];

  /// The resumes whose window has a request waiting.
  final Set<String> pending = {};

  @override
  Future<bool> claim(String resumeId) async {
    if (open.contains(resumeId)) return false;
    claimed.add(resumeId);
    return true;
  }

  @override
  Future<bool> isOpen(String resumeId) async => open.contains(resumeId);

  @override
  Future<bool> ask(String resumeId) async {
    asked.add(resumeId);
    return answers;
  }

  @override
  Future<bool> take(String resumeId) async => pending.remove(resumeId);
}
