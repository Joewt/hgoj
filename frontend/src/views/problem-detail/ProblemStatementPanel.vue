<script setup lang="ts">
import { nextTick, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import {
  Collection,
  CopyDocument,
  Grid,
  Star,
  StarFilled,
  Tickets,
  View,
} from '@element-plus/icons-vue'
import type { ProblemDetail } from '@/api/client'
import MarkdownView from '@/components/MarkdownView.vue'
import DifficultyBadge from '@/components/DifficultyBadge.vue'
import CommentSection from '@/components/comments/CommentSection.vue'
import { useCatalogLabels } from '@/composables/useCatalogLabels'

const props = defineProps<{
  problem: ProblemDetail
  contestId: number | null
  contestLabel: string | null
  isSplitLayout: boolean
  leftRatio: number
  leftTab: 'statement' | 'discussion'
  tagsRevealed: boolean
}>()

const emit = defineEmits<{
  (e: 'update:leftTab', v: 'statement' | 'discussion'): void
  (e: 'update:tagsRevealed', v: boolean): void
  (e: 'toggle-layout'): void
  (e: 'toggle-favorite'): void
  (e: 'open-add-to-list'): void
  (e: 'copy', text: string): void
}>()

const { t } = useI18n()
const route = useRoute()
const { bankName, tagName: tagLabel } = useCatalogLabels()

const commentSectionRef = ref<any>(null)

function commentIdFromHash(): number | null {
  const match = /^#comment-(\d+)$/.exec(route.hash)
  return match ? Number(match[1]) : null
}

/** 讨论面板可见后再触发锚点定位（CommentSection 提供 revealComment 公开方法）。 */
async function revealHashComment() {
  const id = commentIdFromHash()
  if (!id || props.contestId || props.leftTab !== 'discussion') return
  await nextTick()
  await commentSectionRef.value?.revealComment?.(id)
}

watch(
  () => props.leftTab,
  (tab) => {
    if (tab === 'discussion') void revealHashComment()
  },
)

watch(
  () => route.hash,
  () => {
    void revealHashComment()
  },
)

onMounted(() => {
  void revealHashComment()
})
</script>

<template>
  <section
    class="pane statement-pane"
    :style="isSplitLayout ? { width: `${leftRatio}%` } : undefined"
  >
    <div class="pane-header">
      <div class="title-group">
        <router-link
          v-if="contestId"
          :to="`/contests/${contestId}`"
          class="pid-pill mono contest-back-link"
        >
          {{ t('problemDetail.header.contestLink', { id: contestId, label: contestLabel }) }}
        </router-link>
        <span v-else class="pid-pill mono">#{{ problem.id }}</span>
        <h1 class="problem-heading">{{ problem.title }}</h1>
      </div>
      <div class="header-actions">
        <template v-if="!contestId">
          <el-button
            size="small"
            text
            :title="
              problem.is_favorited
                ? t('problemDetail.favorite.remove')
                : t('problemDetail.favorite.add')
            "
            :aria-label="
              problem.is_favorited
                ? t('problemDetail.favorite.remove')
                : t('problemDetail.favorite.add')
            "
            @click="emit('toggle-favorite')"
          >
            <el-icon :class="{ 'fav-active': problem.is_favorited }">
              <StarFilled v-if="problem.is_favorited" />
              <Star v-else />
            </el-icon>
          </el-button>
          <el-button
            size="small"
            text
            :title="t('problemDetail.lists.addTo')"
            :aria-label="t('problemDetail.lists.addTo')"
            @click="emit('open-add-to-list')"
          >
            <el-icon><Collection /></el-icon>
          </el-button>
        </template>
        <el-button
          size="small"
          text
          :title="isSplitLayout ? t('problemDetail.layout.stack') : t('problemDetail.layout.split')"
          :aria-label="isSplitLayout ? t('problemDetail.layout.stack') : t('problemDetail.layout.split')"
          @click="emit('toggle-layout')"
        >
          <el-icon><Tickets v-if="isSplitLayout" /><Grid v-else /></el-icon>
        </el-button>
      </div>
    </div>

    <div class="meta-pills tabular-nums">
      <DifficultyBadge v-if="!contestId" :difficulty="problem.difficulty" compact />
      <router-link
        v-if="!contestId && problem.bank"
        :to="{ path: '/problems', query: { bank: problem.bank.slug } }"
        class="meta-pill bank-link"
      >
        {{ bankName(problem.bank) }}
      </router-link>
      <span class="meta-pill">{{
        t('problemDetail.meta.timeLimit', { value: problem.time_limit_ms })
      }}</span>
      <span class="meta-pill">{{
        t('problemDetail.meta.memoryLimit', {
          value: Math.round(problem.memory_limit_kb / 1024),
        })
      }}</span>
      <span class="meta-pill">{{
        t('problemDetail.meta.accepted', {
          accepted: problem.accepted_count,
          total: problem.submission_count,
        })
      }}</span>
      <span v-if="problem.is_special_judge" class="meta-pill spj">{{
        t('problemDetail.meta.specialJudge')
      }}</span>
    </div>

    <div v-if="!contestId" class="left-pane-tabs">
      <button
        type="button"
        class="lp-tab"
        :class="{ active: leftTab === 'statement' }"
        @click="emit('update:leftTab', 'statement')"
      >
        {{ t('problemDetail.tabs.statement') }}
      </button>
      <button
        type="button"
        class="lp-tab"
        :class="{ active: leftTab === 'discussion' }"
        @click="emit('update:leftTab', 'discussion')"
      >
        {{ t('problemDetail.tabs.discussion') }}
      </button>
    </div>

    <div v-if="leftTab === 'discussion' && !contestId" class="statement-scroll">
      <CommentSection ref="commentSectionRef" target-type="problem" :target-id="problem.id" />
    </div>

    <div v-else class="statement-scroll">
      <div v-if="problem.statement_md" class="section-block">
        <h2>{{ t('problemDetail.statement.description') }}</h2>
        <MarkdownView :content="problem.statement_md" />
      </div>

      <div v-if="problem.input_md" class="section-block">
        <h2>{{ t('problemDetail.statement.inputFormat') }}</h2>
        <MarkdownView :content="problem.input_md" />
      </div>

      <div v-if="problem.output_md" class="section-block">
        <h2>{{ t('problemDetail.statement.outputFormat') }}</h2>
        <MarkdownView :content="problem.output_md" />
      </div>

      <div v-if="problem.sample_input || problem.sample_output" class="section-block">
        <h2>{{ t('problemDetail.statement.samples') }}</h2>
        <div class="sample-grid">
          <div class="sample-box">
            <div class="sample-head">
              <span>{{ t('problemDetail.statement.sampleInput') }}</span>
              <el-button
                size="small"
                text
                :aria-label="t('common.actions.copy')"
                @click="emit('copy', problem.sample_input)"
              >
                <el-icon><CopyDocument /></el-icon>
              </el-button>
            </div>
            <pre class="sample-pre mono">{{ problem.sample_input }}</pre>
          </div>
          <div class="sample-box">
            <div class="sample-head">
              <span>{{ t('problemDetail.statement.sampleOutput') }}</span>
              <el-button
                size="small"
                text
                :aria-label="t('common.actions.copy')"
                @click="emit('copy', problem.sample_output)"
              >
                <el-icon><CopyDocument /></el-icon>
              </el-button>
            </div>
            <pre class="sample-pre mono">{{ problem.sample_output }}</pre>
          </div>
        </div>
      </div>

      <div v-if="problem.hint_md" class="section-block">
        <h2>{{ t('problemDetail.statement.hint') }}</h2>
        <MarkdownView :content="problem.hint_md" />
      </div>

      <div v-if="!contestId && problem.tags && problem.tags.length > 0" class="section-block tags-block">
        <div v-if="!tagsRevealed" class="tags-spoiler-row">
          <el-button size="small" plain @click="emit('update:tagsRevealed', true)">
            <el-icon class="btn-icon"><View /></el-icon>
            {{ t('problemDetail.tags.reveal', { count: problem.tags.length }) }}
          </el-button>
        </div>
        <div v-else class="detail-tags-row">
          <span class="detail-tags-label">{{ t('problemDetail.tags.label') }}</span>
          <router-link
            v-for="tag in problem.tags"
            :key="tag.id"
            :to="{ path: '/problems', query: { tags: tag.slug } }"
            class="detail-tag-chip"
          >
            <!-- style-allow: backend data-driven tag color -->
            <span class="detail-tag-dot" :style="{ backgroundColor: tag.color }" />
            <span>{{ tagLabel(tag) }}</span>
          </router-link>
        </div>
      </div>

      <div v-if="problem.source" class="section-block source-line">
        {{ t('problemDetail.meta.source', { source: problem.source }) }}
      </div>
    </div>
  </section>
</template>

<style scoped>
.pane {
  display: flex;
  flex-direction: column;
  background: var(--bg-surface);
  min-width: 0;
}

.statement-pane {
  height: 100%;
  border-right: 1px solid var(--border-default);
}

.pane-header {
  padding: var(--space-4) var(--space-5) var(--space-2);
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: var(--space-3);
}

.title-group {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.header-actions {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  flex-shrink: 0;
}

.fav-active {
  color: var(--favorite);
}

.pid-pill {
  padding: 2px var(--space-2);
  border-radius: var(--radius-sm);
  background: var(--bg-subtle);
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
}

.contest-back-link {
  text-decoration: none;
}

.problem-heading {
  margin: 0;
  font-size: var(--fs-xl);
  font-weight: var(--fw-bold);
}

.meta-pills {
  padding: 0 var(--space-5) var(--space-3);
  display: flex;
  gap: var(--space-2);
  flex-wrap: wrap;
  border-bottom: 1px solid var(--border-default);
}

.meta-pill {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  background: var(--bg-subtle);
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-pill);
}

.meta-pill.spj {
  background: var(--verdict-tle-bg);
  color: var(--verdict-tle);
  font-weight: var(--fw-semibold);
}

.bank-link {
  text-decoration: none;
  color: var(--brand-primary);
  font-weight: var(--fw-medium);
}

.bank-link:hover {
  text-decoration: underline;
}

.left-pane-tabs {
  display: flex;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-5) 0;
  border-bottom: 1px solid var(--border-default);
}

.lp-tab {
  border: none;
  background: transparent;
  padding: var(--space-2) var(--space-3);
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  color: var(--text-secondary);
  cursor: pointer;
  border-bottom: 2px solid transparent;
  margin-bottom: -1px;
}

.lp-tab:hover {
  color: var(--text-primary);
}

.lp-tab.active {
  color: var(--brand-primary);
  border-bottom-color: var(--brand-primary);
}

.statement-scroll {
  flex: 1;
  overflow-y: auto;
  padding: var(--space-4) var(--space-5) var(--space-6);
}

.section-block {
  margin-bottom: var(--space-5);
}

.section-block h2 {
  margin: 0 0 var(--space-2);
  font-size: var(--fs-base);
  font-weight: var(--fw-bold);
  color: var(--text-primary);
}

.sample-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: var(--space-3);
}

.sample-box {
  border: 1px solid var(--border-default);
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  overflow: hidden;
}

.sample-head {
  padding: var(--space-1) var(--space-2);
  border-bottom: 1px solid var(--border-default);
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.sample-pre {
  margin: 0;
  padding: var(--space-2) var(--space-3);
  font-size: var(--fs-sm);
  white-space: pre-wrap;
  word-break: break-all;
}

.tags-block {
  padding-top: var(--space-2);
  border-top: 1px dashed var(--border-default);
}

.detail-tags-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-2);
}

.detail-tags-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  font-weight: var(--fw-semibold);
}

.detail-tag-chip {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: var(--space-1) var(--space-2);
  border-radius: var(--radius-pill);
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
  color: var(--text-primary);
  font-size: var(--fs-xs);
  text-decoration: none;
}

.detail-tag-chip:hover {
  border-color: var(--brand-primary);
  color: var(--brand-primary);
}

.detail-tag-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
}

.source-line {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.btn-icon {
  margin-right: var(--space-1);
}

@media (max-width: 767.98px) {
  .sample-grid {
    grid-template-columns: 1fr;
  }
}
</style>
