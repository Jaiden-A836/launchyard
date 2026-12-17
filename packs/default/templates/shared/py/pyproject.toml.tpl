[build-system]
requires = ["setuptools>=61"]
build-backend = "setuptools.build_meta"

[project]
name = "@@slug@@"
version = "@@version@@"
description = "@@description@@"
readme = "README.md"
license = { text = "MIT" }
requires-python = ">=3.9"
classifiers = ["License :: OSI Approved :: MIT License", "Programming Language :: Python :: 3"]

[project.scripts]
@@slug@@ = "@@snake@@.__main__:main"

[tool.setuptools]
packages = ["@@snake@@"]
