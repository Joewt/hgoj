<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { HomeContestSpotlight } from '@/api/client'
import type { ContestPhase } from '@/composables/useHomeDashboard'
import { formatDateTime } from '@/i18n/datetime'

const props = defineProps<{
  contest: HomeContestSpotlight
  phase: ContestPhase
  remainingMs: number
}>()

const { t } = useI18n()

const scoringLabel = computed(() =>
  props.contest.scoring_rule === 'leetcode' ? 'LeetCode' : props.contest.scoring_rule.toUpperCase(),
)

const statusLabel = computed(() => {
  if (props.phase === 'running') return t('home.spotlight.running')
  if (props.phase === 'upcoming') return t('home.spotlight.upcoming')
  return t('home.spotlight.ended')
})

const countdown = computed(() => {
  if (props.phase === 'ended') {
    return {
      label: t('home.spotlight.endedLabel'),
      value: formatDateTime(props.contest.end_at, false),
    }
  }
  const ms = props.remainingMs
  const days = Math.floor(ms / 86_400_000)
  const hours = Math.floor((ms % 86_400_000) / 3_600_000)
  const minutes = Math.max(1, Math.floor((ms % 3_600_000) / 60_000))
  const parts: string[] = []
  if (days > 0) parts.push(t('home.spotlight.duration.days', { d: days }))
  if (hours > 0) parts.push(t('home.spotlight.duration.hours', { h: hours }))
  if (days === 0) parts.push(t('home.spotlight.duration.minutes', { m: minutes }))
  return {
    label: t(
      props.phase === 'running' ? 'home.spotlight.remainingLabel' : 'home.spotlight.startsInLabel',
    ),
    value: parts.join(' '),
  }
})

const startText = computed(() => formatDateTime(props.contest.start_at, false))
</script>

<template>
  <aside class="contest-spotlight" aria-live="off">
    <div class="spotlight-head">
      <span class="eyebrow">{{ t('home.spotlight.title') }}</span>
      <span class="status" :class="`status-${phase}`">
        <i aria-hidden="true" />{{ statusLabel }}
      </span>
    </div>

    <h2 class="spotlight-title">
      <router-link :to="`/contests/${contest.id}`">{{ contest.title }}</router-link>
    </h2>

    <div class="spotlight-meta">
      <span class="tag">{{ scoringLabel }}</span>
      <span v-if="contest.is_rated" class="tag tag-rated">{{ t('home.spotlight.rated') }}</span>
      <span>{{ t('home.spotlight.problems', { count: contest.problem_count }) }}</span>
      <span class="dot-sep" aria-hidden="true">·</span>
      <span class="meta-time">{{ startText }}</span>
    </div>

    <div class="countdown tabular-nums">
      <span class="countdown-label">{{ countdown.label }}</span>
      <span class="countdown-value">{{ countdown.value }}</span>
    </div>

    <div class="spotlight-actions">
      <router-link :to="`/contests/${contest.id}`" class="enter-link">
        <el-button type="primary" class="enter-btn">{{ t('home.spotlight.enter') }}</el-button>
      </router-link>
      <router-link to="/contests" class="all-link">
        {{ t('home.spotlight.allContests') }} →
      </router-link>
    </div>
  </aside>
</template>

<style scoped>
.contest-spotlight {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-4);
  border: 1px solid var(--border-default);
  border-radius: var(--radius-lg);
  background: var(--bg-surface);
  box-shadow: var(--shadow-sm);
  min-width: 0;
}

.spotlight-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.eyebrow {
  color: var(--text-secondary);
  font-size: var(--fs-xs);
  font-weight: var(--fw-semibold);
  letter-spacing: 0.4px;
}

.status {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-semibold);
  white-space: nowrap;
}

.status i {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}

.status-running {
  color: var(--verdict-ac);
  background: var(--verdict-ac-bg);
}

.status-upcoming {
  color: var(--verdict-tle);
  background: var(--verdict-tle-bg);
}

.status-ended {
  color: var(--text-secondary);
  background: var(--bg-subtle);
}

.spotlight-title {
  margin: 0;
  font-size: var(--fs-lg);
  font-weight: var(--fw-bold);
  line-height: var(--lh-tight);
}

.spotlight-title a {
  color: inherit;
  text-decoration: none;
}

.spotlight-title a:hover {
  color: var(--brand-primary);
}

.spotlight-meta {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}

.tag {
  padding: 1px 7px;
  border: 1px solid var(--border-default);
  border-radius: var(--radius-xs);
  color: var(--text-secondary);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-medium);
}

.tag-rated {
  border-color: transparent;
  color: var(--accent-emerald);
  background: var(--accent-emerald-bg);
}

.countdown {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: var(--space-2);
  margin-top: var(--space-1);
  padding: 8px 12px;
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
}

.countdown-label {
  color: var(--text-secondary);
  font-size: var(--fs-xs);
}

.countdown-value {
  font-family: var(--font-mono);
  font-size: var(--fs-xl);
  font-weight: var(--fw-bold);
  white-space: nowrap;
}

.spotlight-actions {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  margin-top: var(--space-1);
}

.enter-link {
  flex: 1;
  text-decoration: none;
}

.enter-btn {
  width: 100%;
}

.all-link {
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  text-decoration: none;
  white-space: nowrap;
}

.all-link:hover {
  color: var(--brand-primary);
}

.dot-sep {
  color: var(--border-strong);
}

@media (max-width: 1023.98px) {
  .contest-spotlight {
    max-width: none;
  }
}
</style>
