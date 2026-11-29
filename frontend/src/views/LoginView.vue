<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { api } from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

const loading = ref(false)
const captchaImg = ref('')
const form = reactive({
  identifier: '',
  password: '',
  captcha_id: '',
  captcha_code: '',
})

async function refreshCaptcha() {
  if (!auth.site.captcha_enabled) return
  const { data } = await api.POST('/api/v1/auth/captcha')
  if (data) {
    form.captcha_id = data.captcha_id
    captchaImg.value = `data:image/png;base64,${data.png_base64}`
    form.captcha_code = ''
  }
}

async function handleSubmit() {
  loading.value = true
  try {
    const res = await auth.login({
      identifier: form.identifier,
      password: form.password,
      captcha_id: auth.site.captcha_enabled ? form.captcha_id : undefined,
      captcha_code: auth.site.captcha_enabled ? form.captcha_code : undefined,
    })
    ElMessage.success('登录成功')
    if (res.user?.must_change_password) {
      router.push('/change-password')
    } else {
      const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/problems'
      router.push(redirect)
    }
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '登录失败')
    await refreshCaptcha()
  } finally {
    loading.value = false
  }
}

onMounted(async () => {
  if (!auth.initialized) await auth.fetchMe()
  await refreshCaptcha()
})
</script>

<template>
  <div class="auth-wrap">
    <div class="surface-card auth-card">
      <h1>登录 {{ auth.site.name }}</h1>
      <p class="sub">使用用户名或邮箱登录开始刷题</p>

      <el-form label-position="top" @submit.prevent="handleSubmit">
        <el-form-item label="用户名或邮箱">
          <el-input v-model="form.identifier" autocomplete="username" placeholder="username 或 email" />
        </el-form-item>

        <el-form-item label="密码">
          <el-input
            v-model="form.password"
            type="password"
            show-password
            autocomplete="current-password"
            placeholder="请输入密码"
          />
        </el-form-item>

        <el-form-item v-if="auth.site.captcha_enabled" label="验证码">
          <div class="captcha-row">
            <el-input v-model="form.captcha_code" placeholder="输入右侧字符" />
            <img
              v-if="captchaImg"
              :src="captchaImg"
              alt="captcha"
              class="captcha-img"
              title="点击刷新验证码"
              @click="refreshCaptcha"
            />
          </div>
        </el-form-item>

        <el-button type="primary" native-type="submit" :loading="loading" style="width: 100%; margin-top: 6px">
          登录
        </el-button>
      </el-form>

      <div v-if="auth.site.registration_enabled" class="auth-footer">
        还没有账号？<router-link to="/register">立即注册</router-link>
      </div>
    </div>
  </div>
</template>

<style scoped>
.auth-wrap {
  min-height: calc(100vh - 56px);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
}

.auth-card {
  width: 100%;
  max-width: 400px;
  padding: 28px;
}

.auth-card h1 {
  margin: 0;
  font-size: 20px;
  font-weight: 700;
}

.sub {
  margin: 6px 0 20px;
  font-size: 13.5px;
  color: var(--text-secondary);
}

.captcha-row {
  display: flex;
  gap: 10px;
  width: 100%;
}

.captcha-img {
  height: 32px;
  border-radius: 6px;
  border: 1px solid var(--border-default);
  cursor: pointer;
}

.auth-footer {
  margin-top: 16px;
  text-align: center;
  font-size: 13.5px;
  color: var(--text-secondary);
}

.auth-footer a {
  color: var(--brand-primary);
  text-decoration: none;
  font-weight: 500;
}
</style>
