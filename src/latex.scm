[(line_comment) (block_comment) (comment_environment)] @comment

((generic_command arg: (curly_group) @markup.italic) @_cmd
  (#match? @_cmd "^\\\\(emph|textit|textsl)\\{"))
((generic_command arg: (curly_group) @markup.strong) @_cmd
  (#match? @_cmd "^\\\\textbf\\{"))
((generic_command arg: (curly_group) @markup.raw) @_cmd
  (#match? @_cmd "^\\\\(texttt|verb)\\{"))

(command_name) @keyword
(_ command: _ @keyword)

(begin name: (curly_group_text (text) @label))
(end name: (curly_group_text (text) @label))
(environment_definition name: (_) @label)

(part text: (_) @markup.heading)
(chapter text: (_) @markup.heading)
(section text: (_) @markup.heading)
(subsection text: (_) @markup.heading)
(subsubsection text: (_) @markup.heading)
(paragraph text: (_) @markup.heading)
(subparagraph text: (_) @markup.heading)
(title_declaration text: (_) @markup.heading)

(label_definition name: (_) @markup.link)
(label_reference names: (_) @markup.link)
(label_reference_range from: (_) @markup.link to: (_) @markup.link)
(citation keys: (_) @markup.link)
(hyperlink uri: (_) @markup.link)

(package_include paths: (_) @string)
(class_include path: (_) @string)
(latex_include path: (_) @string)
(graphics_include path: (_) @string)
(bibtex_include paths: (_) @string)

(key_value_pair key: (_) @property)

[(displayed_equation) (inline_formula) (math_environment)] @markup.math

(operator) @operator
["{" "}" "[" "]"] @punctuation
