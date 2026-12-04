import 'dart:io';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:path/path.dart' as p;

/// Which Fill a form windows are open, and how one is asked to come to the front.
///
/// A window holds a lock on a file named after its resume for as long as its process lives, so
/// that a crash or a kill releases it. A process that wants to open a window for the same
/// resume finds the lock held, leaves a request file, and the window finds it at its next check,
/// deletes it and comes to the front.
abstract interface class FillFormInstances {
  /// Takes the place of the window of [resumeId] for this process; `false` when another
  /// process holds it.
  Future<bool> claim(String resumeId);

  /// Whether a process holds the window of [resumeId].
  Future<bool> isOpen(String resumeId);

  /// Asks the window of [resumeId] to come to the front and waits briefly for it to answer;
  /// `false` when none did.
  Future<bool> ask(String resumeId);

  /// Whether someone asked the window of [resumeId] to come to the front since the last call;
  /// forgets the request.
  Future<bool> take(String resumeId);
}

/// [FillFormInstances] through files in a folder both processes can reach.
final class FileFillFormInstances implements FillFormInstances {
  /// Instances kept in [folder], created when needed; the system's temporary folder by default.
  FileFillFormInstances({
    Directory? folder,
    this.timeout = const Duration(milliseconds: 2500),
    this.interval = const Duration(milliseconds: 100),
  }) : folder =
           folder ?? Directory(p.join(Directory.systemTemp.path, folderName));

  /// Name of the folder inside the system's temporary folder.
  static const String folderName = 'resume-generator-fill-form';

  /// Where the locks and requests are kept.
  final Directory folder;

  /// How long [ask] waits for an answer.
  final Duration timeout;

  /// How often [ask] looks for an answer.
  final Duration interval;

  /// The locks this process holds; they are released when it ends.
  final List<RandomAccessFile> _held = [];

  File _file(String resumeId, String extension) =>
      File(p.join(folder.path, '${Uri.encodeComponent(resumeId)}.$extension'));

  /// Locks the file of [resumeId]; `null` when another process holds it.
  Future<RandomAccessFile?> _lock(String resumeId) async {
    await folder.create(recursive: true);
    final file = await _file(resumeId, 'lock').open(mode: FileMode.append);
    try {
      await file.lock(FileLock.exclusive);
      return file;
    } on FileSystemException {
      await file.close();
      return null;
    }
  }

  @override
  Future<bool> claim(String resumeId) async {
    try {
      final held = await _lock(resumeId);
      if (held == null) return false;
      _held.add(held);
      return true;
    } on FileSystemException {
      // Without a place to keep the lock the window opens anyway, unguarded.
      return true;
    }
  }

  @override
  Future<bool> isOpen(String resumeId) async {
    try {
      final free = await _lock(resumeId);
      if (free == null) return true;
      await free.close();
      return false;
    } on FileSystemException {
      return false;
    }
  }

  @override
  Future<bool> ask(String resumeId) async {
    final request = _file(resumeId, 'front');
    try {
      await folder.create(recursive: true);
      await request.writeAsString('');
      final deadline = DateTime.now().add(timeout);
      while (DateTime.now().isBefore(deadline)) {
        await Future<void>.delayed(interval);
        if (!await request.exists()) return true;
      }
      if (await request.exists()) await request.delete();
    } on FileSystemException {
      return false;
    }
    return false;
  }

  @override
  Future<bool> take(String resumeId) async {
    final request = _file(resumeId, 'front');
    try {
      if (!await request.exists()) return false;
      await request.delete();
      return true;
    } on FileSystemException {
      return false;
    }
  }
}

/// The windows this process knows about and talks to.
final fillFormInstancesProvider = Provider<FillFormInstances>(
  (ref) => FileFillFormInstances(),
);
