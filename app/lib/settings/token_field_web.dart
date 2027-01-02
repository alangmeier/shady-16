import 'package:flutter/material.dart';
import 'package:web/web.dart' as web;

/// On the web, a real `<input type="password">` in the look of a [TextField].
///
/// Flutter paints a [TextField] on a canvas. The page has an input for it only while it has the
/// focus, and opening a password manager takes the focus away, so there was nothing to fill.
class TokenField extends StatefulWidget {
  const TokenField({super.key, required this.controller, required this.label, required this.onSubmitted});

  final TextEditingController controller;
  final String label;
  final VoidCallback onSubmitted;

  @override
  State<TokenField> createState() => _TokenFieldState();
}

class _TokenFieldState extends State<TokenField> {
  final _focus = FocusNode();
  web.HTMLInputElement? _input;

  @override
  void initState() {
    super.initState();
    widget.controller.addListener(_showText);
    _focus.addListener(_moveFocus);
  }

  @override
  void didUpdateWidget(TokenField old) {
    super.didUpdateWidget(old);
    if (old.controller == widget.controller) return;
    old.controller.removeListener(_showText);
    widget.controller.addListener(_showText);
    _showText();
  }

  @override
  void dispose() {
    widget.controller.removeListener(_showText);
    _focus.dispose();
    super.dispose();
  }

  void _showText() {
    final input = _input;
    if (input != null && input.value != widget.controller.text) input.value = widget.controller.text;
  }

  /// Gives the input the focus when Flutter's focus arrives here, for example with Tab.
  void _moveFocus() {
    if (!_focus.hasFocus) {
      // To Flutter's own element: with the focus nowhere, Flutter drops it from the next control.
      if (_input case final input? when input == web.document.activeElement) {
        (input.closest('flutter-view') as web.HTMLElement?)?.focus(web.FocusOptions(preventScroll: true));
      }
      return;
    }
    // A text field that had the focus holds on to it until the end of the frame.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _focus.hasFocus) _input?.focus();
    });
    WidgetsBinding.instance.scheduleFrame();
  }

  void _create(Object element) {
    final input = web.HTMLInputElement()
      ..type = 'password'
      ..name = 'password'
      ..autocomplete = 'current-password'
      ..value = widget.controller.text;
    input.setAttribute('aria-label', widget.label);
    input.style
      ..boxSizing = 'border-box'
      ..width = '100%'
      ..height = '100%'
      ..margin = '0'
      ..padding = '0'
      ..border = 'none'
      ..outline = 'none'
      ..background = 'transparent'
      ..fontFamily = 'sans-serif';
    input.onInput.listen((_) => widget.controller.text = input.value);
    input.onFocus.listen((_) => _focus.requestFocus());
    input.onBlur.listen((_) {
      // Not when the whole window lost the focus, for example to a password manager.
      if (mounted && _focus.hasFocus && web.document.hasFocus()) _focus.unfocus();
    });
    final form = element as web.HTMLFormElement;
    form.style
      ..width = '100%'
      ..height = '100%'
      ..margin = '0';
    // Enter submits the form.
    form.onSubmit.listen((event) {
      event.preventDefault();
      widget.onSubmitted();
    });
    form.append(input);
    _input = input;
    _style();
  }

  void _style() {
    final input = _input;
    if (input == null) return;
    final theme = Theme.of(context);
    String css(Color color) => '#${(color.toARGB32() & 0xFFFFFF).toRadixString(16).padLeft(6, '0')}';
    input.style
      ..setProperty('color-scheme', theme.brightness.name)
      ..color = css(theme.colorScheme.onSurface)
      ..caretColor = css(theme.colorScheme.primary)
      ..fontSize = '${MediaQuery.textScalerOf(context).scale(16)}px';
  }

  @override
  Widget build(BuildContext context) {
    _style();
    return Focus(
      focusNode: _focus,
      // Otherwise Tab stops twice here: the view has a focus node of its own.
      descendantsAreFocusable: false,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: _focus.requestFocus,
        child: ListenableBuilder(
          listenable: Listenable.merge([widget.controller, _focus]),
          builder: (context, child) => InputDecorator(
            decoration: InputDecoration(labelText: widget.label, border: const OutlineInputBorder()),
            baseStyle: Theme.of(context).textTheme.bodyLarge,
            isFocused: _focus.hasFocus,
            isEmpty: widget.controller.text.isEmpty,
            child: child,
          ),
          child: SizedBox(
            height: MediaQuery.textScalerOf(context).scale(24),
            child: HtmlElementView.fromTagName(tagName: 'form', onElementCreated: _create),
          ),
        ),
      ),
    );
  }
}
