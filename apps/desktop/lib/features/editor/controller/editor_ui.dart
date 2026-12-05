import 'package:rg_ui/rg_ui.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The tabs of the inspector.
enum InspectorTab {
  /// Theme, page, type and accent.
  design,

  /// The job post and what the version includes.
  content,

  /// The screening check.
  check,

  /// The agent server.
  agent;

  /// The text on the tab.
  String get label => switch (this) {
    design => tr('Design'),
    content => tr('Content'),
    check => tr('Check'),
    agent => tr('Agent'),
  };
}

/// A request to bring a node of the resume into view on the canvas.
@immutable
final class ScrollRequest {
  /// Asks to show [nodeId]; [serial] makes a repeated request for the same node count again.
  const ScrollRequest(this.nodeId, this.serial);

  /// The node to show.
  final String nodeId;

  /// Counts the requests.
  final int serial;
}

/// How the window's panels and the canvas are set. It lives only as long as the window.
@immutable
final class EditorUiState {
  /// The initial layout: both panels open at 100 %.
  const EditorUiState({
    this.outlineOpen = true,
    this.inspectorOpen = true,
    this.tab = InspectorTab.design,
    this.zoom = 1,
    this.fitWidth = false,
    this.fitZoom = 1,
    this.selectedSection,
    this.scrollRequest,
    this.matchKeywords = false,
    this.customizing = false,
  });

  /// Whether the outline is open; closed it shrinks to a rail of icons.
  final bool outlineOpen;

  /// Whether the inspector is shown.
  final bool inspectorOpen;

  /// The inspector tab.
  final InspectorTab tab;

  /// The zoom used when [fitWidth] is off; 1 is 100 %.
  final double zoom;

  /// Whether the page is scaled to the canvas width.
  final bool fitWidth;

  /// The zoom that fits the page width, reported by the canvas.
  final double fitZoom;

  /// The section in view, highlighted in the outline.
  final String? selectedSection;

  /// The last request to scroll the canvas.
  final ScrollRequest? scrollRequest;

  /// Whether "Match keywords" was pressed for the current job post.
  final bool matchKeywords;

  /// Whether the Design tab shows the Customize panel.
  final bool customizing;

  /// The zoom the pages are drawn at.
  double get effectiveZoom => fitWidth ? fitZoom : zoom;

  /// This state with the given values replaced.
  EditorUiState copyWith({
    bool? outlineOpen,
    bool? inspectorOpen,
    InspectorTab? tab,
    double? zoom,
    bool? fitWidth,
    double? fitZoom,
    String? selectedSection,
    ScrollRequest? scrollRequest,
    bool? matchKeywords,
    bool? customizing,
  }) => EditorUiState(
    outlineOpen: outlineOpen ?? this.outlineOpen,
    inspectorOpen: inspectorOpen ?? this.inspectorOpen,
    tab: tab ?? this.tab,
    zoom: zoom ?? this.zoom,
    fitWidth: fitWidth ?? this.fitWidth,
    fitZoom: fitZoom ?? this.fitZoom,
    selectedSection: selectedSection ?? this.selectedSection,
    scrollRequest: scrollRequest ?? this.scrollRequest,
    matchKeywords: matchKeywords ?? this.matchKeywords,
    customizing: customizing ?? this.customizing,
  );
}

/// The zoom steps of the status bar and the shortcuts.
const List<double> zoomSteps = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2, 3];

/// Controller behind [editorUiProvider].
class EditorUiController extends Notifier<EditorUiState> {
  int _serial = 0;

  @override
  EditorUiState build() => const EditorUiState();

  /// Forgets what belongs to the resume that was open (the section in view, the Customize
  /// panel, the keyword match) and keeps how the window is laid out.
  void startResume() => state = EditorUiState(
    outlineOpen: state.outlineOpen,
    inspectorOpen: state.inspectorOpen,
    tab: state.tab,
    zoom: state.zoom,
    fitWidth: state.fitWidth,
  );

  /// Shows or hides the outline.
  void toggleOutline() =>
      state = state.copyWith(outlineOpen: !state.outlineOpen);

  /// Shows or hides the inspector.
  void toggleInspector() =>
      state = state.copyWith(inspectorOpen: !state.inspectorOpen);

  /// Shows the outline and the inspector, both open.
  void showPanels() =>
      state = state.copyWith(outlineOpen: true, inspectorOpen: true);

  /// Opens [tab], showing the inspector when it was hidden.
  void showTab(InspectorTab tab) =>
      state = state.copyWith(tab: tab, inspectorOpen: true);

  /// Zooms in one step.
  void zoomIn() => _stepZoom(1);

  /// Zooms out one step.
  void zoomOut() => _stepZoom(-1);

  /// Sets the zoom to [zoom] within the first and the last zoom step: pinching and scrolling
  /// with ⌘ or Ctrl zoom smoothly, between the steps.
  void zoomTo(double zoom) => state = state.copyWith(
    zoom: zoom.clamp(zoomSteps.first, zoomSteps.last).toDouble(),
    fitWidth: false,
  );

  /// Sets 100 %.
  void actualSize() => state = state.copyWith(zoom: 1, fitWidth: false);

  /// Scales the page to the canvas width.
  void fit() => state = state.copyWith(fitWidth: true);

  /// The canvas reports the zoom that fits its width.
  void reportFitZoom(double zoom) {
    if ((zoom - state.fitZoom).abs() > 0.0005) {
      state = state.copyWith(fitZoom: zoom);
    }
  }

  /// Marks [nodeId] as the section in view.
  void selectSection(String nodeId) {
    if (nodeId != state.selectedSection) {
      state = state.copyWith(selectedSection: nodeId);
    }
  }

  /// Selects [nodeId] and asks the canvas to scroll to it.
  void scrollTo(String nodeId) => state = state.copyWith(
    selectedSection: nodeId,
    scrollRequest: ScrollRequest(nodeId, ++_serial),
  );

  /// Opens the Design tab on the Customize panel.
  void customizeTheme() => state = state.copyWith(
    tab: InspectorTab.design,
    inspectorOpen: true,
    customizing: true,
  );

  /// Leaves the Customize panel for the Design tab.
  void closeCustomizing() => state = state.copyWith(customizing: false);

  /// Shows the keyword match of the job post.
  void matchKeywords() => state = state.copyWith(matchKeywords: true);

  void _stepZoom(int direction) {
    final current = state.effectiveZoom;
    double? next;
    if (direction > 0) {
      next = zoomSteps.where((step) => step > current + 0.001).firstOrNull;
    } else {
      next = zoomSteps.reversed
          .where((step) => step < current - 0.001)
          .firstOrNull;
    }
    if (next != null) state = state.copyWith(zoom: next, fitWidth: false);
  }
}

/// The panels, zoom and selection of the editor window.
final editorUiProvider = NotifierProvider<EditorUiController, EditorUiState>(
  EditorUiController.new,
);
