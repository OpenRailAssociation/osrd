FROM node:24-alpine AS front_build
WORKDIR /app

ARG OSRD_GIT_DESCRIBE
ENV VITE_OSRD_GIT_DESCRIBE=${OSRD_GIT_DESCRIBE}

COPY . /app

# Ignore scripts to ensure none of our dependencies need to run code at
# install time, because this is a common attack vector
RUN --mount=type=cache,target=/root/.npm \
    npm ci --ignore-scripts

ENV NODE_OPTIONS="--max_old_space_size=4096"
RUN npm run build
