import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

class RegistrationLogLink extends StatelessWidget {
  const RegistrationLogLink({
    super.key,
    required this.enabled,
    required this.load,
    required this.translate,
    required this.child,
  });

  final bool enabled;
  final Future<String> Function() load;
  final String Function(String) translate;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (!enabled) return child;
    final title = translate('Last connection log');
    return Tooltip(
      message: title,
      child: InkWell(
        onTap: () => _showLog(context, title),
        child: DefaultTextStyle.merge(
          style: const TextStyle(decoration: TextDecoration.underline),
          child: child,
        ),
      ),
    );
  }

  void _showLog(BuildContext context, String title) {
    final log = load();
    showDialog<void>(
      context: context,
      builder: (context) => FutureBuilder<String>(
        future: log,
        builder: (context, snapshot) {
          final text = snapshot.data ?? '';
          return AlertDialog(
            title: Text(title),
            scrollable: true,
            content: SizedBox(
              width: 460,
              child: snapshot.connectionState != ConnectionState.done
                  ? const LinearProgressIndicator()
                  : text.isEmpty
                      ? Text(translate('No connection log available'))
                      : SelectableText(text),
            ),
            actions: [
              if (text.isNotEmpty)
                TextButton(
                  onPressed: () => Clipboard.setData(ClipboardData(text: text)),
                  child: Text(translate('Copy to clipboard')),
                ),
              TextButton(
                onPressed: () => Navigator.of(context).pop(),
                child: Text(translate('Close')),
              ),
            ],
          );
        },
      ),
    );
  }
}
