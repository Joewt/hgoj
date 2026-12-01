<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ContestRuleConfig, JudgeResult, ScoringRule } from '@/api/client'
import { CONTEST_PRESETS, defaultRuleConfigFor, type ContestPreset } from '@/constants/contestPresets'

const props = defineProps<{
  scoringRule: ScoringRule
  ruleConfig: ContestRuleConfig
  freezeMinutes: number
  hideOtherSubmissions: boolean
  isRated: boolean
  canToggleRated: boolean
}>()

const emit = defineEmits<{
  (e: 'update:scoringRule', val: ScoringRule): void
  (e: 'update:ruleConfig', val: ContestRuleConfig): void
  (e: 'update:freezeMinutes', val: number): void
  (e: 'update:hideOtherSubmissions', val: boolean): void
  (e: 'update:isRated', val: boolean): void
}>()

const { t } = useI18n()
const advancedOpen = ref<string[]>([])

const ignorableResults: { value: JudgeResult; label: string }[] = [
  { value: 'compile_error', label: 'CE' },
  { value: 'internal_error', label: 'IE' },
  { value: 'presentation_error', label: 'PE' },
  { value: 'runtime_error', label: 'RE' },
  { value: 'time_limit_exceeded', label: 'TLE' },
  { value: 'memory_limit_exceeded', label: 'MLE' },
  { value: 'output_limit_exceeded', label: 'OLE' },
  { value: 'wrong_answer', label: 'WA' },
]

function patchConfig<K extends keyof ContestRuleConfig>(key: K, val: ContestRuleConfig[K]) {
  emit('update:ruleConfig', { ...props.ruleConfig, [key]: val })
}

function handleScoringRuleChange(next: ScoringRule) {
  emit('update:scoringRule', next)
  const defaults = defaultRuleConfigFor(next)
  emit('update:ruleConfig', {
    ...props.ruleConfig,
    penalty_per_wrong_sec: defaults.penalty_per_wrong_sec,
    penalty_mode: defaults.penalty_mode,
    time_precision: defaults.time_precision,
    show_balloon: defaults.show_balloon,
  })
}

function applyPreset(preset: ContestPreset) {
  emit('update:scoringRule', preset.scoring_rule)
  emit('update:freezeMinutes', preset.freeze_minutes)
  emit('update:hideOtherSubmissions', preset.hide_other_submissions)
  emit('update:ruleConfig', {
    ...preset.rule_config,
    ignored_penalty_results: [...preset.rule_config.ignored_penalty_results],
  })
}

const penaltyMinutes = computed({
  get: () => Math.round((props.ruleConfig.penalty_per_wrong_sec / 60) * 10) / 10,
  set: (v: number) => {
    const secs = Math.max(0, Math.min(7200, Math.round((Number(v) || 0) * 60)))
    patchConfig('penalty_per_wrong_sec', secs)
  },
})
</script>

<template>
  <div class="rule-editor">
    <div class="section-label">{{ t('adminContests.presets.title') }}</div>
    <div class="preset-grid">
      <button
        v-for="p in CONTEST_PRESETS"
        :key="p.id"
        type="button"
        class="preset-card"
        @click="applyPreset(p)"
      >
        <div class="preset-name">{{ t(p.nameKey) }}</div>
        <div class="preset-desc">{{ t(p.descKey) }}</div>
      </button>
    </div>

    <div class="grid-2" style="margin-top: 12px">
      <el-form-item :label="t('adminContests.dialog.scoringRule')">
        <el-radio-group :model-value="scoringRule" @update:model-value="(v: unknown) => handleScoringRuleChange(v as ScoringRule)">
          <el-radio-button value="acm">ACM</el-radio-button>
          <el-radio-button value="leetcode">LeetCode</el-radio-button>
          <el-radio-button value="oi">OI / IOI</el-radio-button>
        </el-radio-group>
      </el-form-item>

      <el-form-item :label="t('adminContests.dialog.freezeMinutes')">
        <el-input-number
          :model-value="freezeMinutes"
          :min="0"
          :max="10080"
          style="width: 100%"
          @update:model-value="(v: number | undefined) => emit('update:freezeMinutes', Number(v) || 0)"
        />
      </el-form-item>
    </div>

    <div class="grid-2">
      <el-form-item :label="t('adminContests.rules.penaltyMinutes')">
        <el-input-number
          v-model="penaltyMinutes"
          :min="0"
          :max="120"
          :step="5"
          :disabled="ruleConfig.penalty_mode === 'none'"
          style="width: 100%"
        />
      </el-form-item>

      <el-form-item :label="t('adminContests.rules.penaltyMode')">
        <el-select
          :model-value="ruleConfig.penalty_mode"
          style="width: 100%"
          @update:model-value="(v: ContestRuleConfig['penalty_mode']) => patchConfig('penalty_mode', v)"
        >
          <el-option value="cumulative" :label="t('adminContests.rules.penaltyModes.cumulative')" />
          <el-option value="max_ac_plus_penalty" :label="t('adminContests.rules.penaltyModes.maxAcPlusPenalty')" />
          <el-option value="none" :label="t('adminContests.rules.penaltyModes.none')" />
        </el-select>
      </el-form-item>
    </div>

    <div v-if="scoringRule === 'oi'" class="grid-2">
      <el-form-item :label="t('adminContests.rules.oiStrategy')">
        <el-radio-group
          :model-value="ruleConfig.oi_score_strategy"
          @update:model-value="(v: unknown) => patchConfig('oi_score_strategy', v as 'best' | 'last')"
        >
          <el-radio-button value="best">{{ t('adminContests.rules.oiStrategies.best') }}</el-radio-button>
          <el-radio-button value="last">{{ t('adminContests.rules.oiStrategies.last') }}</el-radio-button>
        </el-radio-group>
      </el-form-item>

      <el-form-item :label="t('adminContests.rules.oiHideFeedback')">
        <el-switch
          :model-value="ruleConfig.oi_hide_feedback_during_contest"
          @update:model-value="(v: unknown) => patchConfig('oi_hide_feedback_during_contest', Boolean(v))"
        />
        <span class="inline-hint">{{ t('adminContests.rules.oiHideFeedbackHint') }}</span>
      </el-form-item>
    </div>

    <el-collapse v-model="advancedOpen" class="adv-collapse">
      <el-collapse-item :title="t('adminContests.rules.advancedTitle')" name="adv">
        <div class="grid-2">
          <el-form-item :label="t('adminContests.rules.timePrecision')">
            <el-radio-group
              :model-value="ruleConfig.time_precision"
              @update:model-value="(v: unknown) => patchConfig('time_precision', v as 'minute' | 'second')"
            >
              <el-radio-button value="minute">{{ t('adminContests.rules.precisions.minute') }}</el-radio-button>
              <el-radio-button value="second">{{ t('adminContests.rules.precisions.second') }}</el-radio-button>
            </el-radio-group>
          </el-form-item>

          <el-form-item :label="t('adminContests.rules.tieBreaker')">
            <el-select
              :model-value="ruleConfig.tie_breaker"
              style="width: 100%"
              @update:model-value="(v: ContestRuleConfig['tie_breaker']) => patchConfig('tie_breaker', v)"
            >
              <el-option value="standard" :label="t('adminContests.rules.tieBreakers.standard')" />
              <el-option value="last_ac_time" :label="t('adminContests.rules.tieBreakers.lastAcTime')" />
            </el-select>
          </el-form-item>
        </div>

        <el-form-item :label="t('adminContests.rules.ignoredResults')">
          <el-checkbox-group
            :model-value="ruleConfig.ignored_penalty_results"
            @update:model-value="(v: unknown) => patchConfig('ignored_penalty_results', v as JudgeResult[])"
          >
            <el-checkbox v-for="r in ignorableResults" :key="r.value" :value="r.value">
              {{ r.label }}
            </el-checkbox>
          </el-checkbox-group>
        </el-form-item>

        <div class="grid-2">
          <el-form-item :label="t('adminContests.rules.medalMode')">
            <el-radio-group
              :model-value="ruleConfig.medal_mode"
              @update:model-value="(v: unknown) => patchConfig('medal_mode', v as 'none' | 'ratio' | 'count')"
            >
              <el-radio-button value="none">{{ t('adminContests.rules.medalModes.none') }}</el-radio-button>
              <el-radio-button value="ratio">{{ t('adminContests.rules.medalModes.ratio') }}</el-radio-button>
              <el-radio-button value="count">{{ t('adminContests.rules.medalModes.count') }}</el-radio-button>
            </el-radio-group>
          </el-form-item>

          <el-form-item v-if="ruleConfig.medal_mode !== 'none'" :label="t('adminContests.rules.medalRequireSolved')">
            <el-switch
              :model-value="ruleConfig.medal_require_solved"
              @update:model-value="(v: unknown) => patchConfig('medal_require_solved', Boolean(v))"
            />
          </el-form-item>
        </div>

        <div v-if="ruleConfig.medal_mode !== 'none'" class="grid-3">
          <el-form-item :label="t('adminContests.rules.medalGold', { unit: ruleConfig.medal_mode === 'ratio' ? '%' : '' })">
            <el-input-number
              :model-value="ruleConfig.medal_gold"
              :min="0"
              :max="ruleConfig.medal_mode === 'ratio' ? 100 : 10000"
              style="width: 100%"
              @update:model-value="(v: number | undefined) => patchConfig('medal_gold', Number(v) || 0)"
            />
          </el-form-item>
          <el-form-item :label="t('adminContests.rules.medalSilver', { unit: ruleConfig.medal_mode === 'ratio' ? '%' : '' })">
            <el-input-number
              :model-value="ruleConfig.medal_silver"
              :min="0"
              :max="ruleConfig.medal_mode === 'ratio' ? 100 : 10000"
              style="width: 100%"
              @update:model-value="(v: number | undefined) => patchConfig('medal_silver', Number(v) || 0)"
            />
          </el-form-item>
          <el-form-item :label="t('adminContests.rules.medalBronze', { unit: ruleConfig.medal_mode === 'ratio' ? '%' : '' })">
            <el-input-number
              :model-value="ruleConfig.medal_bronze"
              :min="0"
              :max="ruleConfig.medal_mode === 'ratio' ? 100 : 10000"
              style="width: 100%"
              @update:model-value="(v: number | undefined) => patchConfig('medal_bronze', Number(v) || 0)"
            />
          </el-form-item>
        </div>

        <div class="switch-grid">
          <el-checkbox
            :model-value="ruleConfig.freeze_after_end"
            @update:model-value="(v: unknown) => patchConfig('freeze_after_end', Boolean(v))"
          >
            {{ t('adminContests.rules.freezeAfterEnd') }}
          </el-checkbox>
          <el-checkbox
            :model-value="ruleConfig.show_frozen_pending"
            @update:model-value="(v: unknown) => patchConfig('show_frozen_pending', Boolean(v))"
          >
            {{ t('adminContests.rules.showFrozenPending') }}
          </el-checkbox>
          <el-checkbox
            :model-value="ruleConfig.show_zero_solved"
            @update:model-value="(v: unknown) => patchConfig('show_zero_solved', Boolean(v))"
          >
            {{ t('adminContests.rules.showZeroSolved') }}
          </el-checkbox>
          <el-checkbox
            :model-value="ruleConfig.exclude_managers_from_rank"
            @update:model-value="(v: unknown) => patchConfig('exclude_managers_from_rank', Boolean(v))"
          >
            {{ t('adminContests.rules.excludeManagers') }}
          </el-checkbox>
          <el-checkbox
            :model-value="ruleConfig.starred_can_first_blood"
            @update:model-value="(v: unknown) => patchConfig('starred_can_first_blood', Boolean(v))"
          >
            {{ t('adminContests.rules.starredCanFirstBlood') }}
          </el-checkbox>
          <el-checkbox
            :model-value="ruleConfig.show_balloon"
            @update:model-value="(v: unknown) => patchConfig('show_balloon', Boolean(v))"
          >
            {{ t('adminContests.rules.showBalloon') }}
          </el-checkbox>
          <el-checkbox
            :model-value="ruleConfig.show_school"
            @update:model-value="(v: unknown) => patchConfig('show_school', Boolean(v))"
          >
            {{ t('adminContests.rules.showSchool') }}
          </el-checkbox>
          <el-checkbox
            v-if="canToggleRated"
            :model-value="isRated"
            @update:model-value="(v: unknown) => emit('update:isRated', Boolean(v))"
          >
            {{ t('adminContests.rules.isRated') }}
          </el-checkbox>
        </div>
      </el-collapse-item>
    </el-collapse>
  </div>
</template>

<style scoped>
.rule-editor {
  margin-bottom: 12px;
}
.section-label {
  font-size: 13px;
  font-weight: 600;
  color: var(--text-primary);
  margin-bottom: 8px;
}
.preset-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(126px, 1fr));
  gap: 8px;
}
.preset-card {
  text-align: left;
  padding: 8px 10px;
  border-radius: 8px;
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
  color: var(--text-primary);
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;
}
.preset-card:hover {
  border-color: var(--brand-primary);
  background: var(--bg-surface);
}
.preset-name {
  font-size: 12.5px;
  font-weight: 700;
  margin-bottom: 2px;
}
.preset-desc {
  font-size: 11px;
  color: var(--text-secondary);
  line-height: 1.35;
}
.grid-2 {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}
.grid-3 {
  display: grid;
  grid-template-columns: 1fr 1fr 1fr;
  gap: 10px;
}
.switch-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 6px 12px;
  margin-top: 6px;
}
.inline-hint {
  margin-left: 8px;
  font-size: 12px;
  color: var(--text-secondary);
}
.adv-collapse {
  margin-top: 4px;
  border-radius: 8px;
}
</style>
