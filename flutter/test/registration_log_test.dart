import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_hbb/common/widgets/registration_log.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  Widget status(Future<String> Function() load, {bool enabled = true}) =>
      MaterialApp(
        home: Scaffold(
          body: RegistrationLogLink(
            enabled: enabled,
            translate: (key) => key,
            load: load,
            child: const Text('Status'),
          ),
        ),
      );

  testWidgets('offline status reads and copies the latest failure on tap',
      (tester) async {
    String? copied;
    final messenger = tester.binding.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') copied = call.arguments['text'];
      return null;
    });
    addTearDown(() =>
        messenger.setMockMethodCallHandler(SystemChannels.platform, null));
    var reason = 'Connecting';
    await tester.pumpWidget(status(() async => reason));
    reason = 'WSS certificate fingerprint mismatch';
    await tester.tap(find.text('Status'));
    await tester.pumpAndSettle();
    expect(find.text('Last connection log'), findsOneWidget);
    expect(find.text(reason), findsOneWidget);
    await tester.tap(find.text('Copy to clipboard'));
    await tester.pumpAndSettle();
    expect(copied, reason);
    await tester.tap(find.text('Close'));
    await tester.pumpAndSettle();
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('empty log has no copy action', (tester) async {
    await tester.pumpWidget(status(() async => ''));
    await tester.tap(find.text('Status'));
    await tester.pumpAndSettle();
    expect(find.text('No connection log available'), findsOneWidget);
    expect(find.text('Copy to clipboard'), findsNothing);
  });

  testWidgets('ready or stopped service leaves the status alone',
      (tester) async {
    await tester.pumpWidget(status(() async => 'log', enabled: false));
    await tester.tap(find.text('Status'));
    await tester.pumpAndSettle();
    expect(find.byType(AlertDialog), findsNothing);
  });
}
