# pico 常用英汉词典

数据来自 [skywind3000/ECDICT 的 ecdict.csv](https://github.com/skywind3000/ECDICT/blob/39cfb9672c0906b63569e0453c2e6abfb9ab182a/ecdict.csv)，按上游 [MIT 许可](LICENSE) 分发。原始 CSV 的 SHA-256 为 d1ecbdf9ee2b920afb6f430ca6b6bb9f559588cf0dff86e04bd255f9390843cc。

在 desktop 目录运行 `python scripts/compact_dictionary.py /path/to/ecdict.csv`。选择两个词频表中任一排名前 30000、考试标签、星级、核心词及常用短语和技术词，添加来自 exchange 字段的屈折变化。未使用外部词形表、音频或其他数据集。释义与音标沿用上游，词形索引会有歧义，非完整词库。

当前快照包含 80707 个释义词条（含 43347 个短语）和 28586 个附加词形索引，共 109293 个查询键。文件开头是小端页数，每个索引项依次为首词长度（u8）、页压缩长度（u32 LE）、首词字节。之后是每页至多 256 行的 zlib 数据。各行以制表符分隔词、音标、中文释义、原型、变形、标签。查询使用索引二分查找，仅在首次查询时创建小型索引，按需解压一至两页。
