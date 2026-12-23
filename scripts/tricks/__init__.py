"""The known tricks of docs/known-tricks.md, section 3, one by one on a real server.

`server.py tricks` runs them. Each case is a function below `tricks/`, with `@case(number)`.
"""

from tricks import blocks, containers, effects, entering, fighting, machines, mobs, nature, others
from tricks.frame import SETTINGS, Trial, chosen, regions

# One file each; they run side by side.
TOPICS = [
    topic.__name__.split(".")[1] for topic in (blocks, containers, effects, entering, fighting, machines, mobs, nature, others)
]

__all__ = ["SETTINGS", "TOPICS", "Trial", "chosen", "regions"]
