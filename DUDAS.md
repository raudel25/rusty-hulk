# Dudas sobre la especificación de HULK

Decisiones que tomamos sin poder confirmarlas con la especificación, revisadas
contra https://github.com/matcom/hulk. La especificación completa está en
`pages/appendix-hulk-syntax.qmd`; los números de línea (L) se refieren a ese
archivo.

Veredicto: **confirmado** (el compilador ya hace lo que dice la
especificación), **contradice** (hay que cambiar el compilador), **parcial** o
**no especificado** (decisión nuestra).

## Cambios aplicados a partir de la especificación

| # | Cambio |
|---|---|
| 6 | `Iterable` sin `reset` |
| 24 | Prohibido heredar de `Number`, `String` y `Boolean` |
| 22 | Propiedades privadas también para los tipos hijos |
| 10 | Los vectores tienen `size(): Number` |
| 18 | `==` y `!=` solo con `Number` (decisión tomada ante la ambigüedad) |
| 26 | Propiedades y métodos en espacios de nombres separados |
| 3 | `range` devuelve el tipo predefinido `Range`, que implementa `Iterable` y `Number*` |
| 16 | Los argumentos sin anotar se infieren solo por su uso en el cuerpo |
| 27 | `base(...)` dentro de los métodos |
| — | `self` oculto por una variable se comporta como una variable normal |
| — | Los operandos sin tipo de `@`/`@@` se infieren como `String` (L769), para que el ejemplo de `base` de la especificación (L545–561) compile |

## Decisiones nuestras sobre lo que la especificación no cubre

- **Funciones como valores** (extensión de functores): si dos funciones no
  tienen ancestro común y comparten un único protocolo de firma, el `if` entre
  ellas tiene ese protocolo y no `Object`, para que el resultado se pueda
  llamar.

## Pendiente de decidir

- **Protocolo `Indexable`**: no está en la especificación; respalda `v[i]` y
  `v[i] := x`. (`Comparable` se eliminó.)
- **`Object` mantiene `toString`, `hash` y `equals`** aunque la especificación
  diga que no tiene miembros públicos (decisión nuestra).

## Funciones y constantes predefinidas

1. **`print`** — no especificado. L53 solo dice que imprime el resultado de
   cualquier expresión. Se queda `print(value: Object): Object`.
2. **`log`** — confirmado. L103: "`log(<base>, <value>)` computes the logarithm
   of a value in a given base".
3. **`range`** — contradice. L922: "the builtin `range` function, which returns
   an instance of the builtin `Range` type", definido en L925–931 con
   `next(): Boolean` y `current(): Number`. Solo existe con dos argumentos
   (L424).
4. **Otras predefinidas** — confirmado. L97–106: `sqrt`, `sin`, `cos`, `exp`,
   `log`, `rand`, `print`, `PI` y `E`. No hay `parse`.
5. **`PI` y `E`** — confirmado. L106: "two global constants: `PI` and `E`".

## Protocolos e iterables

6. **`Iterable`** — contradice. L916–919: `protocol Iterable { next() :
   Boolean; current() : Object; }`, sin `reset`.
7. **Varianza en los protocolos** — confirmado. L899: "method and type
   arguments are considered *contravariant*, and return values *covariant*".
8. **`Dog*` como `Animal*`** — no especificado directamente, pero se deduce:
   `T*` es un protocolo que extiende `Iterable` con `current(): T` (L980–986) y
   los protocolos se comparan estructuralmente (L909).
9. **Vectores invariantes** — no especificado. `T[]` es un tipo nominal
   `Vector_T` (L1079–1090), así que la invarianza es lo coherente.
10. **Vectores** — parcial. L1028: tienen `size(): Number`. L1030: se indexan con
    `[]`. No dice nada de asignar `v[i] := x`; se queda permitido. La
    especificación es inconsistente: L1028 dice que tienen `next`/`current` y
    L1087 que tienen `iter()` (el protocolo `Enumerable`, una extensión).
11. **Comparaciones** — confirmado que no existe `Comparable` (L365). La
    sobrecarga de operadores es una extensión opcional (L744).

## Tipos e inferencia

12. **Ancestro común** — confirmado. L711: "the lowest common ancestor of the
    types of each branch, or ultimately `Object`". Nuestro caso especial para
    funciones (elegir el protocolo común si es único) no está en la
    especificación.
13. **Tipos no inferibles** — confirmado que son error. L703: "if the type
    inferer cannot infer the type of some symbol, a semantic error will be
    thrown". L845: "All types left as `Any` will be reported as errors".
14. **Variables sin anotar** — confirmado. L721: el tipo es "equivalent to the
    type infered for its initialization expression".
15. **`let` con varias variables** — confirmado. L227–230: "every variable is
    effectively bound in a new scope".
16. **Argumentos sin anotar** — contradice. L723: el tipo es "the lowest (most
    specific) type that would be consistent with the use of that argument in
    the method or function body. If more than one type in different branches of
    the type hierarchy would be consistent, the type inferer must fail". Las
    llamadas no aportan información. Para los argumentos de un tipo, L724: según
    su uso en los inicializadores de las propiedades.

## Operadores

17. **`@` y `@@`** — confirmado para `String` y `Number`. L89: "concatenated with
    other strings (or the string representation of numbers)".
18. **`==` y `!=`** — ambiguo. L365 los lista como "Arithmetic comparison
    operators" junto con `<` y `>`, lo que sugiere solo `Number`. Hoy aceptan
    cualquier tipo.

## Tipos, constructores y herencia

19. **Argumentos heredados del constructor** — confirmado. L521: "By default, a
    type inherits its parent type arguments".
20. **`type Dog()` frente a `type Dog`** — no especificado; la especificación
    solo usa `type Point {` (L454).
21. **Argumentos del constructor en los métodos** — confirmado que no son
    visibles. L508: los inicializadores ven los argumentos del tipo pero no
    `self`. L466: los métodos ven los símbolos globales y `self`.
22. **Propiedades privadas** — contradice. L447: "Attributes are always private
    ... (not even inheritors)". `self.x` solo vale si `x` está declarada en el
    propio tipo.
23. **`new Object()`** — no especificado. L512: `Object` "has no public
    members". Se queda permitido.
24. **Heredar de `Number`, `String` o `Boolean`** — contradice. L538: "it is a
    semantic error to inherit from these types".
25. **Sobrescritura de métodos** — confirmado. L542: "provided the exact same
    signature is used". La varianza solo aplica a protocolos (L899–901).
26. **Método y propiedad con el mismo nombre** — contradice nuestra
    implementación. El `Range` de la especificación (L928–931) tiene la
    propiedad `current` y el método `current()`, así que deben ir en espacios de
    nombres separados.

## Sintaxis

27. **`base(...)`** — en la especificación, núcleo del lenguaje. L564: "The
    `base` symbol in every method refers to the implementation of the parent".
    No está implementado.
28. **Macros (`def`, `match`)** — extensión (L3, L1224–1449). También son
    extensiones las lambdas y los functores (L1093–1222) y `Enumerable` con los
    vectores generadores (L1038–1047).
29. **`as`** — no especificado en compilación. L665: es un error en tiempo de
    ejecución si el tipo dinámico no es adecuado.
30. **Tipo de `while` y `for`** — confirmado. L711: "determined by the type of
    the body. This is the case of `let`, `while`, and `for`".

## Otras reglas de la especificación

- **`self` no es palabra reservada** (L466–474): se puede ocultar con un `let` o
  un argumento. `self := ...` es error (L601), pero hoy también lo reportamos
  cuando `self` está oculto.
- **Inicializadores de propiedades** (L451, L508): toda propiedad debe tener
  inicializador, y no pueden usar `self` ni otras propiedades. Ya se cumple.
- **Funciones** (L148–150): un solo espacio de nombres global, sin sobrecarga, y
  pueden llamar a funciones declaradas después. Ya se cumple.
- **Anotar con `Iterable`** (L965): la variable del `for` queda como `Object`.
  Ya se cumple.
