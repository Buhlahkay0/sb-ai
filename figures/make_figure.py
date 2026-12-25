"""Makes the thinking-time graph for the report. Run from the repo folder: python3 figures/make_figure.py"""
import csv
import math

import matplotlib.pyplot as plt

BLUE = "#257de0"
GRAY = "#666666"

plt.rcParams["font.family"] = "serif"
plt.rcParams["font.serif"] = ["cmr10"]
plt.rcParams["axes.formatter.use_mathtext"] = True
plt.rcParams["font.size"] = 11
plt.rcParams["pdf.fonttype"] = 42

with open("thinking_time.csv") as file:
    rows = list(csv.DictReader(file))

matches = []
for row in rows:
    if row["iterations_b"] == "43200":
        matches.append((int(row["iterations_a"]), int(row["a_wins"]), int(row["games"])))
matches.sort()

budgets = []
rates = []
low = []
high = []
for budget, wins, games in matches:
    rate = wins / games
    margin = 1.96 * math.sqrt(rate * (1 - rate) / games)
    budgets.append(budget)
    rates.append(100 * rate)
    low.append(100 * (rate - margin))
    high.append(100 * (rate + margin))

fig, ax = plt.subplots(figsize=(5.8, 3.4))
ax.fill_between(budgets, low, high, color=BLUE, alpha=0.15, linewidth=0)
ax.plot(budgets, rates, color=BLUE, linewidth=2, marker="o", markersize=7)
ax.axhline(50, color=GRAY, linewidth=1, linestyle="--")
ax.text(300, 51.3, "equal strength", color=GRAY, fontsize=10)
for i in range(len(budgets)):
    ax.annotate(f"{rates[i]:.0f}", (budgets[i], rates[i]), xytext=(9, -13), textcoords="offset points", ha="center")

ax.set_xlim(0, 22500)
ax.set_xticks([0, 5000, 10000, 15000, 20000])
ax.set_xticklabels(["0", "5,000", "10,000", "15,000", "20,000"])
ax.set_ylim(0, 60)
ax.set_xlabel("Iterations per action")
ax.set_ylabel("Win rate against 43,200-iteration agent (%)", fontsize=10)
for side in ["top", "right"]:
    ax.spines[side].set_visible(False)
fig.tight_layout()
fig.savefig("figures/thinking_time.pdf")
