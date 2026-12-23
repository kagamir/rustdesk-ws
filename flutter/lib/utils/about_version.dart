String aboutVersion(String upstream,
    {String tag = const String.fromEnvironment('RUSTDESK_WS_TAG')}) {
  final project = tag.replaceFirst(RegExp(r'^v(?=\d)'), '');
  return '$upstream-${project.isEmpty ? 'dev' : project}';
}
