"""The known tricks of docs/known-tricks.md, section 3, one by one on a real server.

`server.py tricks` runs them. Each case is a function below `tricks/`, with `@case(number)`.
"""

from tricks import blocks, containers, fighting, machines, mobs, nature
from tricks.frame import ALWAYS, SETTINGS, Trial, chosen, regions

# One file each; they run side by side.
TOPICS = [topic.__name__.split(".")[1] for topic in (blocks, containers, fighting, machines, mobs, nature)]

__all__ = ["ALWAYS", "SETTINGS", "TOPICS", "Trial", "chosen", "regions"]
