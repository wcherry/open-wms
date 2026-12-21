import 'package:material_ui/material_ui.dart';
import 'package:mobile/api_models.dart' show WorkTask;
import 'package:mobile/service.dart';

/// Yard moves for the jockey (design.md §19.3): the next move is claimed for this worker; they
/// take the trailer to the dock or spot it names and scan its code there to confirm. Skip hands
/// the move back. Online only: the server checks the destination is still free.
class YardMovesScreen extends StatefulWidget {
  const YardMovesScreen({super.key, required this.service, required this.warehouseId});

  final Service service;
  final int warehouseId;

  @override
  State<YardMovesScreen> createState() => _YardMovesScreenState();
}

class _YardMovesScreenState extends State<YardMovesScreen> {
  WorkTask? task;
  bool loading = true;
  String? error;
  String? done;
  final scan = TextEditingController();

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    scan.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    setState(() {
      loading = true;
      error = null;
    });
    try {
      final next = await widget.service.nextYardMove(widget.warehouseId);
      setState(() => task = next);
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      setState(() => loading = false);
    }
  }

  Future<void> _confirm() async {
    final id = task?.taskId;
    final code = scan.text.trim();
    if (id == null || code.isEmpty) return;
    try {
      final message = await widget.service.confirmYardMove(id, code);
      scan.clear();
      setState(() => done = message);
      await _load();
    } catch (e) {
      setState(() => error = e.toString());
    }
  }

  Future<void> _skip() async {
    final id = task?.taskId;
    if (id == null) return;
    try {
      await widget.service.skipTask(id);
      setState(() => done = null);
      await _load();
    } catch (e) {
      setState(() => error = e.toString());
    }
  }

  @override
  Widget build(BuildContext context) {
    final t = task;
    return Scaffold(
      appBar: AppBar(title: const Text('Yard moves')),
      body: loading
          ? const Center(child: CircularProgressIndicator())
          : ListView(
              padding: const EdgeInsets.all(16),
              children: [
                if (done != null) Card(color: Colors.green.shade50, child: ListTile(leading: const Icon(Icons.check_circle), title: Text(done!, key: const Key('yardDone')))),
                if (error != null) Text(error!, key: const Key('yardError'), style: TextStyle(color: Theme.of(context).colorScheme.error)),
                if (t == null) ...[
                  const SizedBox(height: 24),
                  const Center(child: Text('No yard moves waiting', key: Key('noYardMoves'))),
                  const SizedBox(height: 12),
                  Center(child: OutlinedButton.icon(onPressed: _load, icon: const Icon(Icons.refresh), label: const Text('Check again'))),
                ] else ...[
                  Card(
                    child: ListTile(
                      leading: const Icon(Icons.local_shipping, size: 36),
                      title: Text(t.title, key: const Key('yardTitle')),
                      subtitle: Text(t.detail),
                    ),
                  ),
                  const SizedBox(height: 12),
                  Text('Take it to ${t.location ?? ''} and scan the code there', style: Theme.of(context).textTheme.titleMedium),
                  const SizedBox(height: 8),
                  TextField(
                    key: const Key('scanYardDestination'),
                    controller: scan,
                    autofocus: true,
                    textInputAction: TextInputAction.go,
                    onSubmitted: (_) => _confirm(),
                    decoration: const InputDecoration(labelText: 'Scan the dock or spot', border: OutlineInputBorder()),
                  ),
                  const SizedBox(height: 12),
                  Row(children: [
                    Expanded(child: FilledButton(key: const Key('confirmYardMove'), onPressed: _confirm, child: const Text('Confirm'))),
                    const SizedBox(width: 12),
                    OutlinedButton(key: const Key('skipYardMove'), onPressed: _skip, child: const Text('Skip')),
                  ]),
                ],
              ],
            ),
    );
  }
}
