import 'service_policy.dart' show projectUrl;

const _projectTag = String.fromEnvironment('RUSTDESK_WS_TAG');

String aboutVersion(String upstream, {String tag = _projectTag}) {
  final project = tag.replaceFirst(RegExp(r'^v(?=\d)'), '');
  return '$upstream-${project.isEmpty ? 'dev' : project}';
}

Uri aboutSourceUri({
  String tag = _projectTag,
  String commit = const String.fromEnvironment('RUSTDESK_WS_COMMIT'),
}) {
  // GitHub needs the original tag, including any leading v.
  final ref = tag.isNotEmpty ? tag : (commit.isNotEmpty ? commit : 'master');
  final repo = Uri.parse(projectUrl);
  return repo
      .replace(pathSegments: [...repo.pathSegments, 'tree', ...ref.split('/')]);
}
