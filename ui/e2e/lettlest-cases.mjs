// Figurene Lettlest-testene og skjermbildene bruker: én per figurtype.
const HEAD = "import numpy as np\nimport matplotlib.pyplot as plt\n";

export const CASES = {
  bars: `${HEAD}
navn = ["Man", "Tir", "Ons", "Tor"]
a = [4, 7, 5, 8]
b = [3, 6, 6, 4]
x = np.arange(4)
plt.bar(x - 0.2, a, 0.4, label="Klasse A")
plt.bar(x + 0.2, b, 0.4, label="Klasse B")
plt.xticks(x, navn)
plt.title("Poeng per dag")
plt.ylabel("Poeng")
plt.legend()
plt.show()`,
  pie: `${HEAD}
plt.pie([40, 25, 20, 15], labels=["Fotball", "Håndball", "Ski", "Annet"], autopct="%1.0f%%")
plt.title("Idrett")
plt.show()`,
  twin: `${HEAD}
x = np.linspace(0, 10, 50)
fig, ax1 = plt.subplots()
ax1.plot(x, x**2, label="Distanse")
ax1.set_xlabel("Tid (s)")
ax1.set_ylabel("Distanse (m)")
ax2 = ax1.twinx()
ax2.plot(x, 2 * x, label="Fart")
ax2.set_ylabel("Fart (m/s)")
fig.legend(loc="upper left", bbox_to_anchor=(0.15, 0.85))
plt.title("To akser")
plt.show()`,
  log: `${HEAD}
x = np.linspace(0, 5, 60)
plt.semilogy(x, 10**x, label="Vekst")
plt.title("Eksponentiell vekst")
plt.xlabel("År")
plt.ylabel("Antall")
plt.legend()
plt.show()`,
  scatter: `${HEAD}
rng = np.random.default_rng(1)
x = rng.normal(0, 1, 5000)
y = 0.6 * x + rng.normal(0, 0.8, 5000)
plt.scatter(x, y, s=12, alpha=0.4, label="Målinger")
plt.title("Mange punkter")
plt.xlabel("x")
plt.ylabel("y")
plt.legend()
plt.show()`,
  scatterSmall: `${HEAD}
plt.scatter([1, 2, 3, 4], [2, 4, 3, 5], s=60, label="Få")
plt.legend()
plt.show()`,
  colormap: `${HEAD}
x = np.linspace(0, 10, 200)
plt.scatter(x, np.sin(x), c=x, cmap="viridis")
plt.colorbar()
plt.show()`,
};
