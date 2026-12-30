# Trial 5 reference

The comparison is against `OntoG-Structure-Operations.zip`, SHA-256
`bfc4dce47a72de5e7a3c62d72ef9cb5d512edfd50723a60455a01b364663691c`.
[prepare.sh](../checks/prepare.sh) restores the old source and package data in an isolated Cargo project. Both builds use the same core, geometry and WD1 crates in this checkout. The checksum list covers the preserved sources, shared engine crates and lock file. Paths in the copied Cargo manifest are adjusted for its depth.

基线为第五轮原型。复原时独立加载原有三位整数词表，使用同一仓库的核心、几何及 WD1 源码。校验清单覆盖历史源码、数据、共享引擎和依赖锁文件。
