/// The text fields of the page in the order a person reads them, which is the order Tab visits
/// them. The core gives the list; empty fields are in it too, so Tab reaches them.
abstract final class ReadingOrder {
  /// The field after [field] in [fields], or `null` when it is the last or is not listed.
  static String? after(List<String> fields, String field) {
    final index = fields.indexOf(field);
    return index < 0 || index + 1 >= fields.length ? null : fields[index + 1];
  }

  /// The field before [field] in [fields], or `null` when it is the first or is not listed.
  static String? before(List<String> fields, String field) {
    final index = fields.indexOf(field);
    return index <= 0 ? null : fields[index - 1];
  }
}
