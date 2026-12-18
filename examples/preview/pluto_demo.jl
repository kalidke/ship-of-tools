### A Pluto.jl notebook ###
# v0.20.28

using Markdown
using InteractiveUtils

# ╔═╡ d691c6a1-6e50-4ec2-828a-5342d075dc96
md"""
# Pluto demo notebook

Fixture used by Ship of Tools's `Ctrl+o` keybind to verify the `pluto.open` flow
end-to-end: NavTree `Ctrl+o` on this file should spawn the Pluto sidecar
on the backend and open this notebook in the OS browser.

- Markdown renders inline
- Reactive cells re-compute when upstream values change
- Saving writes back to disk
"""

# ╔═╡ 41b780d3-c180-45e2-82d5-dcc75084fa5c
x = 2 + 2

# ╔═╡ d4bcd1f2-d69a-48d2-b8d4-eeb8990377e1
y = x * 10

# ╔═╡ a649d4d6-290c-4af7-a889-08010879f457
md"`x = $x`, `y = $y` — change `x` above and watch `y` follow."

# ╔═╡ 00000000-0000-0000-0000-000000000001
PLUTO_PROJECT_TOML_CONTENTS = """
[deps]
"""

# ╔═╡ 00000000-0000-0000-0000-000000000002
PLUTO_MANIFEST_TOML_CONTENTS = """
# This file is machine-generated - editing it directly is not advised

julia_version = "1.13.0"
manifest_format = "2.1"
project_hash = "71853c6197a6a7f222db0f1978c7cb232b87c5ee"

[deps]
"""

# ╔═╡ Cell order:
# ╟─d691c6a1-6e50-4ec2-828a-5342d075dc96
# ╠═41b780d3-c180-45e2-82d5-dcc75084fa5c
# ╠═d4bcd1f2-d69a-48d2-b8d4-eeb8990377e1
# ╟─a649d4d6-290c-4af7-a889-08010879f457
# ╟─00000000-0000-0000-0000-000000000001
# ╟─00000000-0000-0000-0000-000000000002
