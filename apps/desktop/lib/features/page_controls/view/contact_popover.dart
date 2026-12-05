import 'package:flutter/widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/features/editor/controller/editor_controller.dart';
import 'package:resume_generator/features/settings/controller/setting_choices.dart';
import 'package:resume_generator/features/settings/controller/settings_controller.dart';
import 'package:resume_generator/src/bridge/api/on_page.dart';
import 'package:resume_generator/src/bridge/api/views.dart';
import 'package:rg_ui/rg_ui.dart';

import '../controller/page_controls_controller.dart';
import '../controller/phone_region.dart';

/// A contact: email, phone or link, with a value input. A phone number is formatted as you
/// type (unless the setting is off) and read in the region of the settings when it has no
/// country code. With no [contact] a new one is added by Done; Done with a value that does not
/// fit the kind keeps the popover open and says why.
class ContactPopover extends ConsumerStatefulWidget {
  /// The popover of [contact], or of a contact to add.
  const ContactPopover({required this.onDone, this.contact, super.key});

  /// The contact; `null` while a new one is added.
  final String? contact;

  /// Closes the popover.
  final VoidCallback onDone;

  /// Width of the panel.
  static const double width = 300;

  @override
  ConsumerState<ContactPopover> createState() => _ContactPopoverState();
}

class _ContactPopoverState extends ConsumerState<ContactPopover> {
  final TextEditingController _value = TextEditingController();
  late ContactKindView _kind;
  String? _contact;

  /// The kind [_contact] has in the resume. It differs from [_kind] while a change of kind
  /// waits for a value the new kind accepts (a phone number that is not valid yet).
  ContactKindView? _storedKind;
  String? _region;

  /// Whether Done was pressed with a value that is not one of [_kind]; the field then says so
  /// until the value fits.
  bool _refused = false;

  CoreSession get _session =>
      ref.read(editorControllerProvider).requireValue.session;

  EditorController get _editor => ref.read(editorControllerProvider.notifier);

  ResumeCore get _core => ref.read(resumeCoreProvider);

  @override
  void initState() {
    super.initState();
    _contact = widget.contact;
    final existing = _contact == null ? null : _session.contact(_contact!);
    _kind = existing?.kind ?? ContactKindView.phone;
    _storedKind = existing?.kind;
    _region = existing?.region ?? ref.read(phoneRegionProvider);
    if (existing != null) {
      _value.text = existing.kind == ContactKindView.phone
          ? _core.readPhone(existing.value, region: _region).display
          : existing.value;
    }
  }

  @override
  void dispose() {
    _value.dispose();
    super.dispose();
  }

  ContactInput _input(String text) =>
      ContactInput(kind: _kind, value: text, region: _region);

  Future<void> _typed(String text) async {
    if (_refused) setState(() => _refused = !_fits);
    var shown = text;
    if (_kind == ContactKindView.phone) {
      final phone = _core.readPhone(text, region: _region);
      if (phone.region != null) _region = phone.region;
      final format = ref
          .read(currentSettingsProvider)
          .editing
          .formatPhoneNumbers;
      if (format && phone.number != null && phone.display != text) {
        shown = phone.display;
        _value.value = TextEditingValue(
          text: shown,
          selection: TextSelection.collapsed(offset: shown.length),
        );
      }
      setState(() {});
    }
    final id = _contact;
    if (id == null) {
      _draft(shown);
      return;
    }
    if (_kind != _storedKind) {
      await _replace(id, shown);
      return;
    }
    await _editor.edit(
      (session) => session.setContact(id, _input(shown)),
      viewsLater: true,
    );
  }

  /// Tells the page what a new contact would be, so that closing the popover adds it.
  void _draft(String text) => ref
      .read(pageControlsProvider.notifier)
      .draftContact(text.trim().isEmpty ? null : _input(text));

  Future<void> _changeKind(ContactKindView kind) async {
    setState(() {
      _kind = kind;
      _refused = false;
    });
    final id = _contact;
    if (id == null) {
      _draft(_value.text);
      return;
    }
    if (_value.text.isEmpty || _kind == _storedKind) return;
    await _replace(id, _value.text);
  }

  /// Turns the contact into one of [_kind] with [text], once [text] is a value of that kind.
  Future<void> _replace(String id, String text) async {
    ChangeView? change;
    await _editor.edit((session) async {
      change = await session.replaceContact(id, _input(text));
      return change;
    });
    final created = change?.created.firstOrNull;
    if (created == null) return;
    _contact = created;
    _storedKind = _kind;
  }

  bool get _fits =>
      _value.text.trim().isEmpty || _core.isContactValue(_input(_value.text));

  Future<void> _done() async {
    if (!_fits) {
      setState(() => _refused = true);
      return;
    }
    if (_contact == null && _value.text.trim().isNotEmpty) {
      ref.read(pageControlsProvider.notifier).draftContact(null);
      await _editor.edit((session) => session.addContact(_input(_value.text)));
    }
    widget.onDone();
  }

  Future<void> _remove() async {
    final id = _contact;
    if (id != null) {
      await _editor.edit((session) => session.removeNode(id));
    }
    widget.onDone();
  }

  String get _label => switch (_kind) {
    ContactKindView.email => tr('Address'),
    ContactKindView.phone => tr('Number'),
    ContactKindView.link => tr('URL'),
    ContactKindView.location => tr('Place'),
  };

  String? get _error {
    if (!_refused || _fits) return null;
    return switch (_kind) {
      ContactKindView.email => tr(
        'Not an email address, like name@example.com',
      ),
      ContactKindView.phone => tr('Not a valid phone number'),
      ContactKindView.link => tr('Not a web address, like github.com/name'),
      ContactKindView.location => null,
    };
  }

  String? get _hint {
    if (_kind != ContactKindView.phone) return null;
    final region = _region;
    return tr(
      '{region} · formatted as international. Typing 0151... also works.',
      {'region': region == null ? tr('International') : _regionName(region)},
    );
  }

  /// The name of the region [code] in the interface language, or the code when it is unknown.
  String _regionName(String code) =>
      ref
          .read(phoneRegionListProvider)
          .where((region) => region.code == code.toUpperCase())
          .firstOrNull
          ?.name ??
      code;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: ContactPopover.width,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: RgSpacing.x3,
        children: [
          RgSegmentedControl<ContactKindView>(
            semanticLabel: tr('Kind of contact'),
            value: _kind,
            onChanged: _changeKind,
            segments: [
              RgSegment(value: ContactKindView.email, label: tr('Email')),
              RgSegment(value: ContactKindView.phone, label: tr('Phone')),
              RgSegment(value: ContactKindView.link, label: tr('Link')),
            ],
          ),
          RgTextField(
            controller: _value,
            label: _label,
            hint: _hint,
            errorText: _error,
            autofocus: true,
            onChanged: _typed,
            onSubmitted: (_) => _done(),
          ),
          Row(
            children: [
              if (_contact != null)
                RgButton(
                  label: tr('Remove'),
                  icon: RgIcons.trash,
                  kind: RgButtonKind.ghost,
                  onPressed: _remove,
                ),
              const Spacer(),
              RgButton(
                label: tr('Done'),
                kind: RgButtonKind.primary,
                onPressed: _done,
              ),
            ],
          ),
        ],
      ),
    );
  }
}
