<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import {
  api,
  extractApiError,
  type PublicSolutionConfig,
  type TipSolutionResult,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const props = defineProps<{
  modelValue: boolean
  solutionId: number
  solutionTitle: string
  config: PublicSolutionConfig
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', v: boolean): void
  (e: 'tipped', result: TipSolutionResult): void
}>()

const { t } = useI18n()
const auth = useAuthStore()

const visible = computed({
  get: () => props.modelValue,
  set: (v: boolean) => emit('update:modelValue', v),
})

const BASE_PRESETS = [5, 10, 20, 50]

const presets = computed(() =>
  BASE_PRESETS.filter(
    (v) => v >= props.config.tip_min_amount && v <= props.config.tip_max_single,
  ),
)

const amount = ref<number>(10)
const message = ref('')
const submitting = ref(false)
const requestId = ref('')

function makeRequestId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID()
  }
  return `tip-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`
}

watch(visible, (open) => {
  if (open) {
    amount.value = presets.value[0] ?? props.config.tip_min_amount
    message.value = ''
    requestId.value = makeRequestId()
  }
})

async function handleSubmit() {
  submitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/solutions/{id}/tip', {
      params: { path: { id: props.solutionId } },
      body: {
        amount: amount.value,
        message: message.value.trim(),
        client_request_id: requestId.value || undefined,
      },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
      return
    }
    if (auth.user) {
      auth.user.points_balance = data.tipper_balance_after
    }
    ElMessage.success(t('solutions.tip.success', { amount: data.amount }))
    visible.value = false
    emit('tipped', data)
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <el-dialog
    v-model="visible"
    :title="t('solutions.tip.title')"
    width="440px"
    destroy-on-close
  >
    <p class="tip-target truncate">{{ solutionTitle }}</p>
    <p v-if="auth.user" class="tip-balance">
      {{ t('solutions.tip.balanceHint', { balance: auth.user.points_balance }) }}
    </p>

    <el-form label-position="top" @submit.prevent="handleSubmit">
      <el-form-item :label="t('solutions.tip.amountLabel')">
        <div v-if="presets.length > 0" class="preset-row">
          <el-button
            v-for="val in presets"
            :key="val"
            size="small"
            :type="amount === val ? 'primary' : 'default'"
            :plain="amount !== val"
            @click="amount = val"
          >
            {{ val }}
          </el-button>
        </div>
        <div class="custom-amount-row">
          <span class="custom-label">
            {{
              t('solutions.tip.customAmount', {
                min: config.tip_min_amount,
                max: config.tip_max_single,
              })
            }}
          </span>
          <el-input-number
            v-model="amount"
            :min="config.tip_min_amount"
            :max="config.tip_max_single"
            :step="1"
            size="small"
          />
        </div>
      </el-form-item>

      <el-form-item :label="t('solutions.tip.messageLabel')">
        <el-input
          v-model="message"
          type="textarea"
          :rows="2"
          maxlength="120"
          show-word-limit
          :placeholder="t('solutions.tip.messagePlaceholder')"
        />
      </el-form-item>
    </el-form>

    <template #footer>
      <el-button @click="visible = false">{{ t('common.actions.cancel') }}</el-button>
      <el-button type="primary" :loading="submitting" @click="handleSubmit">
        {{ t('solutions.tip.submit', { amount }) }}
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.tip-target {
  margin: 0 0 var(--space-1);
  font-size: var(--fs-sm);
  font-weight: var(--fw-semibold);
  color: var(--text-primary);
}

.tip-balance {
  margin: 0 0 var(--space-4);
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}

.preset-row {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin-bottom: var(--space-3);
  width: 100%;
}

.custom-amount-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  width: 100%;
}

.custom-label {
  font-size: var(--fs-xs);
  color: var(--text-secondary);
}
</style>
