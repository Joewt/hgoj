-- HGOJ v3.10.2 migration: 内置 Rust 语言支持（默认启用）

-- 语言字典按固定编号维护（0001_init.sql 已占用 0-20，含 octave），21 为下一个空闲位。
-- 幂等：已存在同 id 或同 code 的行时保持不动，不覆盖管理端启停状态。
INSERT INTO languages (id, code, name, extension, enabled, sort_order)
VALUES (21, 'rust', 'Rust', 'rs', true, 25)
ON CONFLICT DO NOTHING;
