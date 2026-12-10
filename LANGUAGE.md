# Language Syntax

This document describes the syntax currently implemented by `grammar.pest` and the behavior handled by the parser, type checker, interpreter, and compiler.

## Program and statements

A program is a sequence of statements separated by semicolons. A final semicolon is optional. The same rule applies inside `{ ... }` blocks.

```text
let count = 0;
let next = count + 1;
next
```

Variables are introduced and updated with `let`; bare assignments such as `count = count + 1` are not supported. Variable types are inferred from their initial values, or can be declared with an `int` or `bool` annotation. An annotation must match the initializer and any later assignment.

## Types and values

The value types are `int` and `bool`. Integer literals are decimal digits; boolean literals are `true` and `false`. `void` (also accepted as `Void`) is available as a function return type, but not as a variable or parameter type.

## Functions

Function parameters require type annotations. A return annotation is optional; when omitted, the function's return type is `Void`.

```text
fn add(left: int, right: int) -> int {
    return left + right;
};

fn no_result(value: int) -> void {};

fn inferred_void() {};
```

Functions can be nested and called by name. Calls use parentheses and comma-separated arguments, for example `add(2, 3)`. `return` must be followed by an expression; a bare `return;` is not part of the current syntax.

The type checker verifies explicit `return` expressions and the final implicit expression against the declared or default return type. If that final expression is an `if/else`, each branch is checked against the function type. This is not a general analysis of every possible path through loops and conditionals.

## Expressions

Supported operators, from higher to lower precedence:

| Operators | Meaning |
| --- | --- |
| `+x`, `-x`, `!x` | Unary plus, negation, boolean not |
| `*`, `/` | Multiplication, division |
| `+`, `-` | Addition, subtraction |
| `<`, `<=`, `>`, `>=`, `==`, `!=` | Comparisons |

Parentheses can group expressions. Comparisons produce booleans. Arithmetic operators require integers; `!` requires a boolean.

## Conditional

`if` is an expression. The optional `else` branch has the same block syntax:

```text
let temperature = 18;
let category = if (temperature < 20) { 1 } else { 2 };
```

Each branch evaluates its statements in order, and its final expression is the branch result. Conditions must be boolean.

## Loops

`while` checks its condition before each iteration:

```text
let count = 0;
while (count < 3) {
    let count = count + 1;
};
```

`do ... while` runs the body before checking the condition, so its body runs at least once:

```text
let count = 0;
do {
    let count = count + 1;
} while (count < 3);
```

Loop conditions must be boolean. Loop expressions have type `Void`.

## Current limits

- Source comments are not supported by the grammar.
- Assignment statements must use `let`, including when updating an existing variable.