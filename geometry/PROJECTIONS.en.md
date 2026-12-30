# Drawing diagrams with templates

[简体中文](PROJECTIONS.md) · [Project home](../README.en.md) · [Geometry](README.en.md)

Each exercise family has a `figure/` directory. A filename such as `30-1.txt` controls both stacking order and visibility. The first part orders the layers from back to front by lexicographic filename order. The second part gives the first step at which the layer is visible. Stage 0 is the student's question, stage 1 the first solution step, and so on. Draw fills first, then segments and finally labels. Each file can contain multiple template pairs separated by a blank line.

The first step of the intersecting chords problem asks the reader to connect A and C. The following pair in `30-1.txt` draws the auxiliary line.

~~~text
连接 {p:A} 与 {p:C} 作辅助线。
<path d="M{p:A} L{p:C}" stroke="#1b3548" stroke-width="2.2" stroke-dasharray="7 6"/>
~~~

Both lines use the same slots. You can repeat them or change their order. The second line supplies the SVG. Edit the attributes directly to change the colour, width or dash pattern. Move the pair to `30-2.txt` to reveal the line in the second step, or to `30-0.txt` to show it from the start. If you change the teaching sequence, update the solution text and the expected test results as well.

## Slot reference

The points already use SVG coordinates, with x increasing to the right and y increasing downwards. A slot that refers to two points uses two single-letter names in order. The middle letter of a three-letter angle names its vertex. An integer after an underscore is in canvas units, independent of the units in the exercise. The underscore is part of the slot name.

| Slot | Value | Typical use |
|---|---|---|
| `{p:A}` | x and y separated by one space | Path endpoint |
| `{cx:A}`, `{cy:A}` | x or y coordinate of a point | Circle centre or point label |
| `{len:OA}` | Distance from O to A on the canvas | Circle radius |
| `{mx:AB}`, `{my:AB}` | x or y of the midpoint of AB | Length label |
| `{nx:AB_22}`, `{ny:AB_22}` | For unit direction (dx, dy) from A to B, x or y of the midpoint shifted 22 units along (dy, −dx) | Offset a label from a segment. Reverse AB to BA to switch sides |
| `{ox:OA_24}`, `{oy:OA_24}` | x or y of the point 24 units beyond A in the direction from O to A | Point label outside a circle |
| `{right:PTO_13}` | Path for a right-angle mark at T with sides of length 13 | Use in a path's `d` attribute. Drawing fails if the angle is not a right angle |
| `{arc:APC_21}` | Path for the minor arc of radius 21 centred at P | Put two slots with different radii together in `d` for a double arc |
| `{n:a}` | Mathematical value of a | Given length |
| `{answer:x}` | Question mark until the final step, then the value of x | Unknown length |

For automated checks against the givens, keep `data-segment` on the length labels, `data-point` on the points and `data-circle` on the main circle. Use slots such as `{n:a}` for given lengths. Reserve the canvas distance `{len:OA}` for drawing and positioning.

## Example

One pair draws the circle. A second places the known length of PC beside the segment.

~~~text
以横坐标 {cx:O}、纵坐标 {cy:O} 定圆心，取 {len:OA} 为半径。
<circle data-circle="main" cx="{cx:O}" cy="{cy:O}" r="{len:OA}" stroke="#1b3548" stroke-width="2.5"/>

在 {nx:CP_22}、{ny:CP_22} 处标注 PC 的已知值 {n:c}。
<text data-segment="PC" x="{nx:CP_22}" y="{ny:CP_22}" dy="7.35" font-size="21" fill="#00786c">{n:c}</text>
~~~

These projections only read previously computed points and numbers. If existing geometric operations can construct the points and these projections can fill the SVG, a new exercise family needs only templates. New geometric algorithms or projections require engine support. The fixed canvas has no automatic collision avoidance. Preview the labels after changing point names, numerical ranges or fonts.
