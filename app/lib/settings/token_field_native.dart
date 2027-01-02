import 'package:flutter/material.dart';

/// On Android and iOS, Flutter's own field works with the system's autofill.
class TokenField extends StatelessWidget {
  const TokenField({super.key, required this.controller, required this.label, required this.onSubmitted});

  final TextEditingController controller;
  final String label;
  final VoidCallback onSubmitted;

  @override
  Widget build(BuildContext context) {
    return TextField(
      controller: controller,
      obscureText: true,
      autocorrect: false,
      autofillHints: const [AutofillHints.password],
      textInputAction: TextInputAction.done,
      onSubmitted: (_) => onSubmitted(),
      decoration: InputDecoration(labelText: label, border: const OutlineInputBorder()),
    );
  }
}
