import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:resume_generator/core/core_providers.dart';
import 'package:resume_generator/core/resume_core.dart';
import 'package:resume_generator/core/system_language.dart';
import 'package:resume_generator/features/library/model/library_item.dart';
import 'package:resume_generator/src/bridge/api/library.dart';

/// What the library window shows: a list of the sidebar, narrowed by a search, with the card
/// that is selected.
@immutable
final class LibraryState {
  /// The state for [filter] and [query] showing [listing].
  const LibraryState({
    required this.filter,
    required this.query,
    required this.listing,
    required this.selected,
  });

  /// The list of the sidebar that is open.
  final LibraryFilterView filter;

  /// The text of the search box.
  final String query;

  /// The cards and the numbers beside the sidebar's rows.
  final LibraryListing listing;

  /// The key of the selected card (`keyOf`), or `null` when there is none.
  final String? selected;

  /// Whether a search narrows the list.
  bool get searching => query.trim().isNotEmpty;

  /// The cards.
  List<LibraryEntry> get entries => listing.entries;

  /// The selected card, if it is in the list.
  LibraryEntry? get selectedEntry =>
      entries.where((entry) => keyOf(entry) == selected).firstOrNull;

  /// This state with [selected] replaced.
  LibraryState withSelected(String? selected) => LibraryState(
    filter: filter,
    query: query,
    listing: listing,
    selected: selected,
  );
}

/// The list of the library window and what is done to its cards.
final libraryControllerProvider =
    AsyncNotifierProvider<LibraryController, LibraryState>(
      LibraryController.new,
    );

/// Controller behind [libraryControllerProvider].
///
/// Every change goes to the core and the list is read again, so the cards and the counts are
/// always what the core says. Searching is done by the core: case and diacritics are ignored
/// and every word must be found.
class LibraryController extends AsyncNotifier<LibraryState> {
  int _reads = 0;

  @override
  Future<LibraryState> build() async {
    final library = await ref.watch(libraryProvider.future);
    final listing = await library.listView(LibraryFilterView.all, '');
    return LibraryState(
      filter: LibraryFilterView.all,
      query: '',
      listing: listing,
      selected: _firstKey(listing),
    );
  }

  static String? _firstKey(LibraryListing listing) =>
      listing.entries.isEmpty ? null : keyOf(listing.entries.first);

  LibraryState? get _current => ref.mounted ? state.value : null;

  /// Opens another list of the sidebar.
  Future<void> setFilter(LibraryFilterView filter) {
    final current = _current;
    if (current == null || current.filter == filter) return Future.value();
    return _read(filter: filter, query: current.query, keepSelection: false);
  }

  /// Narrows the list to what matches [query].
  Future<void> setQuery(String query) {
    final current = _current;
    if (current == null || current.query == query) return Future.value();
    return _read(filter: current.filter, query: query, keepSelection: true);
  }

  /// Reads the list again after the data folder changed.
  Future<void> reload() {
    final current = _current;
    if (current == null) return Future.value();
    return _read(
      filter: current.filter,
      query: current.query,
      keepSelection: true,
    );
  }

  Future<void> _read({
    required LibraryFilterView filter,
    required String query,
    required bool keepSelection,
  }) async {
    final library = await ref.read(libraryProvider.future);
    final read = ++_reads;
    final listing = await library.listView(filter, query);
    // Typing can outrun the core: only the answer to the last question is shown.
    if (read != _reads || !ref.mounted) return;
    final previous = _current?.selected;
    final keys = [for (final entry in listing.entries) keyOf(entry)];
    state = AsyncData(
      LibraryState(
        filter: filter,
        query: query,
        listing: listing,
        selected: keepSelection && keys.contains(previous)
            ? previous
            : _firstKey(listing),
      ),
    );
  }

  /// Selects the card with [key].
  void select(String key) {
    final current = _current;
    if (current != null) state = AsyncData(current.withSelected(key));
  }

  /// Moves the selection by [delta] cards in reading order, stopping at the first and the last.
  void moveSelection(int delta) {
    final current = _current;
    if (current == null || current.entries.isEmpty) return;
    final keys = [for (final entry in current.entries) keyOf(entry)];
    final at = keys.indexOf(current.selected ?? '');
    final next = at < 0 ? 0 : (at + delta).clamp(0, keys.length - 1);
    state = AsyncData(current.withSelected(keys[next]));
  }

  Future<CoreLibrary> get _library => ref.read(libraryProvider.future);

  /// Makes a blank resume in the system's language and returns its id.
  Future<String> createBlank() async {
    final id = await (await _library).createBlank(
      language: ref.read(systemLanguageProvider),
    );
    await reload();
    return id;
  }

  /// Copies the resume [id]; the copy becomes the selected card.
  Future<void> duplicate(String id) async {
    final copy = await (await _library).duplicate(id);
    await reload();
    select(copy);
  }

  /// Renames the resume [id].
  Future<void> rename(String id, String name) async {
    await (await _library).rename(id, name);
    await reload();
  }

  /// Archives the resume [id] or brings it back.
  Future<void> setArchived(String id, {required bool archived}) async {
    await (await _library).setArchived(id, archived: archived);
    await reload();
  }

  /// Moves the resume [id] to the trash.
  Future<void> moveToTrash(String id) async {
    await (await _library).moveToTrash(id);
    await reload();
  }

  /// Throws the pending import [id] away.
  Future<void> discardImport(String id) async {
    await (await _library).discardImport(id);
    await reload();
  }
}

/// The picture of a card: a resume's id and when it was saved, so a changed resume asks again.
typedef ThumbnailKey = ({String id, int modified});

/// The width in pixels a thumbnail is asked for: twice the card's 220 for sharp screens.
const int thumbnailRequestWidth = 440;

/// The PNG of a resume's first page.
final thumbnailProvider = FutureProvider.family<Uint8List, ThumbnailKey>((
  ref,
  key,
) async {
  final library = await ref.watch(libraryProvider.future);
  return library.thumbnail(key.id, thumbnailRequestWidth);
});
