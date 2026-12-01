<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { InfoFilled } from '@element-plus/icons-vue'
import type { ContestRow, MedalCutoffs } from '@/api/client'

const props = defineProps<{
  contest: ContestRow
  medalCutoffs?: MedalCutoffs | null
  isFrozen?: boolean
}>()

const { t } = useI18n()
const detailsVisible = ref(false)

const ruleLabel = computed(() => {
  if (props.contest.scoring_rule === 'leetcode') return 'LeetCode'
  if (props.contest.scoring_rule === 'oi') {
    return props.contest.rule_config.oi_score_strategy === 'last' ? 'OI' : 'IOI'
  }
  return 'ACM / ICPC'
})

const penaltyText = computed(() => {
  const cfg = props.contest.rule_config
  if (cfg.penalty_mode === 'none' || cfg.penalty_per_wrong_sec <= 0) {
    return t('contestDetail.rules.noPenalty')
  }
  const mins = Math.round((cfg.penalty_per_wrong_sec / 60) * 10) / 10
  return t('contestDetail.rules.penaltyMinutes', { minutes: mins })
})

const ignoredText = computed(() => {
  const map: Record<string, string> = {
    compile_error: 'CE',
    internal_error: 'IE',
    presentation_error: 'PE',
    runtime_error: 'RE',
    time_limit_exceeded: 'TLE',
    memory_limit_exceeded: 'MLE',
    output_limit_exceeded: 'OLE',
    wrong_answer: 'WA',
  }
  return props.contest.rule_config.ignored_penalty_results.map((r) => map[r] ?? r).join(' / ') || '-'
})
</script>

<template>
  <div class="rule-summary-bar">
    <div class="summary-chips">
      <span class="chip strong">{{ ruleLabel }}</span>
      <span class="chip">{{ penaltyText }}</span>
      <span class="chip">
        {{ contest.rule_config.time_precision === 'second' ? t('contestDetail.rules.precisionSecond') : t('contestDetail.rules.precisionMinute') }}
      </span>
      <span v-if="contest.is_rated" class="chip rated">Rated</span>
      <span v-if="medalCutoffs && !isFrozen" class="medal-legend tabular-nums">
        <span class="m-pill gold">{{ t('contestDetail.medals.goldCount', { count: medalCutoffs.gold }) }}</span>
        <span class="m-pill silver">{{ t('contestDetail.medals.silverCount', { count: medalCutoffs.silver }) }}</span>
        <span class="m-pill bronze">{{ t('contestDetail.medals.bronzeCount', { count: medalCutoffs.bronze }) }}</span>
      </span>
    </div>
    <el-button size="small" text :icon="InfoFilled" @click="detailsVisible = true">
      {{ t('contestDetail.rules.viewDetails') }}
    </el-button>

    <el-dialog v-model="detailsVisible" :title="t('contestDetail.rules.dialogTitle')" width="560px">
      <el-descriptions :column="1" border size="small">
        <el-descriptions-item :label="t('adminContests.dialog.scoringRule')">
          {{ ruleLabel }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminContests.rules.penaltyMode')">
          {{
            contest.rule_config.penalty_mode === 'cumulative'
              ? t('adminContests.rules.penaltyModes.cumulative')
              : contest.rule_config.penalty_mode === 'max_ac_plus_penalty'
                ? t('adminContests.rules.penaltyModes.maxAcPlusPenalty')
                : t('adminContests.rules.penaltyModes.none')
          }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminContests.rules.penaltyMinutes')">
          {{ penaltyText }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminContests.rules.ignoredResults')">
          {{ ignoredText }}
        </el-descriptions-item>
        <el-descriptions-item :label="t('adminContests.rules.tieBreaker')">
          {{
            contest.rule_config.tie_breaker === 'last_ac_time'
              ? t('adminContests.rules.tieBreakers.lastAcTime')
              : t('adminContests.rules.tieBreakers.standard')
          }}
        </el-descriptions-item>
        <el-descriptions-item v-if="contest.scoring_rule === 'oi'" :label="t('adminContests.rules.oiStrategy')">
          {{
            contest.rule_config.oi_score_strategy === 'last'
              ? t('adminContests.rules.oiStrategies.last')
              : t('adminContests.rules.oiStrategies.best')
          }}
        </el-descriptions-item>
        <el-descriptions-item v-if="contest.freeze_minutes > 0" :label="t('adminContests.dialog.freezeMinutes')">
          {{ t('contestDetail.badges.freeze', { minutes: contest.freeze_minutes }) }}
          <span v-if="contest.rule_config.freeze_after_end"> · {{ t('adminContests.rules.freezeAfterEnd') }}</span>
        </el-descriptions-item>
        <el-descriptions-item v-if="contest.rule_config.medal_mode !== 'none'" :label="t('adminContests.rules.medalMode')">
          {{
            contest.rule_config.medal_mode === 'ratio'
              ? `${contest.rule_config.medal_gold}% / ${contest.rule_config.medal_silver}% / ${contest.rule_config.medal_bronze}%`
              : `${contest.rule_config.medal_gold} / ${contest.rule_config.medal_silver} / ${contest.rule_config.medal_bronze}`
          }}
        </el-descriptions-item>
      </el-descriptions>
    </el-dialog>
  </div>
</template>

<style scoped>
.rule-summary-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  padding: 10px 12px;
  margin-bottom: 12px;
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
}
.summary-chips {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.chip {
  font-size: var(--fs-xs);
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  background: var(--bg-surface);
  border: 1px solid var(--border-default);
  color: var(--text-secondary);
}
.chip.strong {
  color: var(--text-primary);
  font-weight: 700;
}
.chip.rated {
  color: var(--verdict-ac);
  border-color: var(--verdict-ac);
  background: var(--verdict-ac-bg);
  font-weight: 700;
}
.medal-legend {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.m-pill {
  font-size: var(--fs-2xs);
  font-weight: 700;
  padding: 2px 7px;
  border-radius: var(--radius-pill);
}
.m-pill.gold {
  color: var(--medal-gold);
  background: var(--medal-gold-bg);
}
.m-pill.silver {
  color: var(--medal-silver);
  background: var(--medal-silver-bg);
}
.m-pill.bronze {
  color: var(--medal-bronze);
  background: var(--medal-bronze-bg);
}
</style>
