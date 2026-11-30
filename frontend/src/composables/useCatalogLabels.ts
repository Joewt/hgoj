import { useI18n } from 'vue-i18n'
import { BANK_CATALOG, TAG_CATALOG, TAG_GROUP_CATALOG, type CatalogEntry } from '@/i18n/catalog'

/**
 * 后端种子分类（题库分区、标签大类、算法标签）的展示文案：
 * - 未改名的内置数据按当前语言展示；
 * - 管理员重命名/新增的数据回退为原始名称，避免翻译覆盖用户数据。
 */
export function useCatalogLabels() {
  const { t } = useI18n()

  function localized(entry: CatalogEntry | undefined, raw?: string | null): string {
    if (!entry) return raw ?? ''
    if (raw && raw !== entry.zh) return raw
    return t(entry.key)
  }

  function bankName(bank?: { slug?: string | null; name?: string | null } | null): string {
    return localized(bank?.slug ? BANK_CATALOG[bank.slug] : undefined, bank?.name)
  }

  function tagName(tag?: { slug?: string | null; name?: string | null } | null): string {
    return localized(tag?.slug ? TAG_CATALOG[tag.slug] : undefined, tag?.name)
  }

  function tagGroupName(name?: string | null): string {
    return localized(name ? TAG_GROUP_CATALOG[name] : undefined, name)
  }

  return { bankName, tagName, tagGroupName }
}