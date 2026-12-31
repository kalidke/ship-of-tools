# What the ready-made pages take

A ready-made page is the full card of a widget; beside it the widget has a graphic for its small card (`SKILL.md`). `sot-fe widget <graphic> --page <name> --data <file.json>`, or `--stdin` for the
data; or in the file itself, beside the graphic, `"page": "<name>", "data": {...}`. The data is one JSON object, whole each time, under 1 MiB. What is not needed may be left out, and is then not
drawn. A picture in the data is a `data:` address of a PNG or a JPEG. What runs, how far it is and how old that is stand in the frame above the page and are given with the widget (`--now`,
`--value`, `--of`, `--read`, `--every`), not in the data.

## training

```json
{"epoch": 47, "epochs": 120, "loss": [0.86, 0.71, 0.55], "validation": [0.9, 0.74, 0.6], "earlier": [{"name": "wider", "loss": [0.95, 0.8]}],
 "learning_rate": 0.001, "pictures": [{"label": "its answer", "image": "data:image/png;base64,..."}]}
```

- `loss`, needed: the training loss from the start, one number an epoch or one a batch. `null` is a gap, and in any list a number may be
  `[epoch, value]`.
- `epoch`, `epochs`: how many are trained and planned. The frame above says them, with the time left, where the widget gives no `--value` of its own.
- `validation`: as `loss`; the words then speak of it. `earlier`: runs to compare with, the same kind of loss; they say ahead or behind.
- `learning_rate`: a number now, or a list. `pictures`: up to 24; labels that repeat make rows.

## computers

```json
{"hours": 1, "hot": 84, "samples": [{"time": 1798400000, "computers": [{"name": "Juniper", "processors": 62, "used": 118, "total": 512,
  "cards": [{"used": 41, "total": 48, "busy": 93, "temperature": 71, "jobs": [{"who": "Ilse", "what": "training", "used": 41}]}]}]}]}
```

- `samples`, needed: oldest first, each with its `time` (Unix seconds, or a text such as `2026-12-27T19:40:00Z`) and its `computers`, 1 to 8 with
  up to 12 cards in all. Add one at each look and send the whole list.
- `used` and `total` are memory in GB, `busy` and `processors` percent, `temperature` degrees C. `jobs`: who holds the card, with what, and how
  much of it. `hot`: from which temperature a card is called too hot. `hours`: how far back to show.

Say in `--now` what watches them, such as `watching 4 computers`, and in `--every` how often it looks. The small card's graphic is what your person asks first, such as `value "3 free"`.

## control

```json
{"question": "How bright must a spot be?", "from": 0, "to": 1, "step": 0.01, "suggest": 0.42, "why": "few points lie near it",
 "scores": [0.1, 0.35, 0.8], "things": "spots", "choices": ["2 spots", "1 spot"], "prefer": "2 spots", "also": "Touching pair"}
```

- `question`, needed, and either `from` and `to` for a number, or `choices`, 2 to 5 texts, or both, `also` then saying what the choices are about.
  `unit` and `step` belong to the number.
- `suggest` and `prefer`: what you would take, and `why` in a few words.
- What the number does, shown as it is moved: `scores`, of which those at or above it count (`"keep": "below"` turns that round), or `heights`, a picture
  as rows of numbers or as a `data:` address whose black is `from` and white is `to`. `things` names what is counted. `picture` is only shown.
- The answer comes to you as a line, `[sot-page] How bright must a spot be? 0.42, Touching pair: 2 spots (pressed 2026-12-29 14:03:27 -07:00)`, with the time of the press. Write the data once more with `"answered": "0.42, 2 spots"`,
  so the widget asks no more, or give another `id` to ask again. The small card has `--state asks` until then. The answer is words and can come late: a program that drives an instrument never waits for it as a go.
  A question of yours in the Queue is not answered by it: close that turn with the same `SITREP-QUESTION:` line again.
