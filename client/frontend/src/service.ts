export async function fetchAll(url: string, queryParams?: any, defaultResponse: any = []){
    return fetchOne(url, queryParams, defaultResponse);
}

export async function fetchOne(url: string, queryParams?: any, defaultResponse: any = {}){
  try{
    if(queryParams){
      const query = Object.keys(queryParams).map(key => key + '=' + queryParams[key]).join('&');
      url = `${url}?${query}`;
    }
    const response = await window.fetch(url)
    if(handleErrors(response)){
      return await response.json()
    }
  } catch (error) {
    console.log("REPSONSE ERROR: ", error);
  }
  return defaultResponse;
}

export async function create(url: string, data: any) {
  const response = await window.fetch(url, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(data),
  });
  if(handleErrors(response)){
    return await response.json()
  }
}

export async function update(url: string, data: any) {
  const response = await window.fetch(url, {
    method: 'PUT',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(data),
  })
  if(handleErrors(response)){
    return await response.json()
  }
}

export async function patch(url: string, data: any) {
  const response = await window.fetch(url, {
    method: 'PATCH',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify(data),
  })
  if(handleErrors(response)){
    return await response.json()
  }
}

export async function remove(url: string) {
  const response = await window.fetch(url, {
    method: 'DELETE',
  })
  if(handleErrors(response)){
    return await response.json()
  }
}

function handleErrors(response: any) : boolean{
    if(response.status === 401) {
        console.log("Not Logged in error: ", response.statusText);
        localStorage.removeItem('user');
        window.location.href = '/login'
    } else if (response.status === 403) {
      console.log("Not allowed: ", response.statusText);
    } else if (response.status === 429) {
      console.log("Too many attempts: ", response.statusText);
    } else if (response.status === 500 || response.status === 404) {
      console.log("Server Error ", response.statusText);
    } else if (response.status === 400) {
      console.log("Bad Request ", response.statusText);
    } else {
        return true
    }
    return false
}