import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:mobile/api_models.dart' show NotificationFeed;
import 'package:mobile/api_views.dart';
import 'package:mobile/api_models.dart' as api show Notification;

/// The unread notifications (new exceptions the user subscribed to), refreshed every
/// [pollEvery]. Real push needs FCM/APNs; until then the app polls (design.md §14.3).
class NotificationsCard extends StatefulWidget {
  const NotificationsCard({super.key, required this.load, required this.markRead, this.pollEvery = const Duration(minutes: 1), this.show = 5});

  final Future<NotificationFeed> Function() load;
  final Future<void> Function(int id) markRead;
  final Duration pollEvery;

  /// How many entries to list.
  final int show;

  @override
  State<NotificationsCard> createState() => _NotificationsCardState();
}

class _NotificationsCardState extends State<NotificationsCard> {
  NotificationFeed? feed;
  String? error;
  Timer? timer;

  @override
  void initState() {
    super.initState();
    refresh();
    timer = Timer.periodic(widget.pollEvery, (_) => refresh());
  }

  @override
  void dispose() {
    timer?.cancel();
    super.dispose();
  }

  Future<void> refresh() async {
    try {
      final latest = await widget.load();
      if (mounted) setState(() { feed = latest; error = null; });
    } catch (e) {
      if (mounted) setState(() => error = e.toString());
    }
  }

  Future<void> dismiss(api.Notification n) async {
    try {
      await widget.markRead(n.id);
      await refresh();
    } catch (e) {
      if (mounted) setState(() => error = e.toString());
    }
  }

  @override
  Widget build(BuildContext context) {
    final unread = feed?.items.where((n) => !n.isRead).take(widget.show).toList() ?? [];
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
          Row(children: [
            const Icon(Icons.notifications),
            const SizedBox(width: 8),
            Text('Notifications', style: Theme.of(context).textTheme.titleMedium),
            const Spacer(),
            if ((feed?.unread ?? 0) > 0) Chip(label: Text('${feed!.unread} new')),
          ]),
          if (error != null) Text(error!, style: TextStyle(color: Theme.of(context).colorScheme.error)),
          if (feed != null && unread.isEmpty) const Padding(padding: EdgeInsets.only(top: 8), child: Text('Nothing new.')),
          for (final n in unread)
            ListTile(
              dense: true,
              contentPadding: EdgeInsets.zero,
              leading: Icon(n.isError ? Icons.error : Icons.warning_amber, color: n.isError ? Colors.red : Colors.orange),
              title: Text(n.message),
              trailing: IconButton(icon: const Icon(Icons.done), tooltip: 'Mark read', onPressed: () => dismiss(n)),
            ),
        ]),
      ),
    );
  }
}
